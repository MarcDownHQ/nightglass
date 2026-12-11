//! Chunk bodies between the host and a follower, each on a QUIC stream of its own beside the channel's messages.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use std::io;

use bytes::Bytes;
use tokio::io::AsyncRead;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;
use wyrmyon_link::{Channel, Stream};

use crate::chunk::{Flow, Framed, Header, read_body, read_header, write_chunk};

/// Chunks read from the other side and not yet handed on, and chunks being read, at most: past them, the readers wait.
pub(super) const ARRIVED_MAX: usize = 16;

/// One chunk to the other side, on a stream of its own: its bytes counted in `uploaded` once sent whole.
pub(super) async fn upload(channel: Arc<Channel>, flow: Flow, view: String, id: i64, body: Bytes, uploaded: Arc<AtomicU64>) {
    let written = async {
        let mut stream = channel.open_stream().await.map_err(std::io::Error::other)?;
        write_chunk(&mut stream, flow, &view, id, &body).await
    }
    .await;
    match written {
        Ok(()) => {
            uploaded.fetch_add(u64::try_from(body.len()).unwrap_or(u64::MAX), Ordering::Relaxed);
        }
        Err(e) => log::info!("sync: chunk {id} of {view} not sent: {e}"),
    }
}

/// Where the other side's chunk streams come from.
pub(super) trait Streams: Send + Sync + 'static {
    type Stream: AsyncRead + Unpin + Send + 'static;

    /// The next stream: None once there are no more.
    fn accept(&self) -> impl Future<Output = Option<Self::Stream>> + Send;
}

impl Streams for Channel {
    type Stream = Stream;

    async fn accept(&self) -> Option<Stream> {
        self.accept_stream().await.ok().flatten()
    }
}

/// The chunks the other side sends on streams of their own, each into `out` once read whole, `readers` read at the
/// same time at most. A chunk whose header `wanted` refuses is dropped with its body unread.
pub(super) async fn incoming<S: Streams>(streams: Arc<S>, readers: usize, wanted: impl Fn(&Header) -> bool + Send + Sync + 'static, out: mpsc::Sender<Framed>) {
    let reading = Arc::new(Semaphore::new(readers));
    let wanted = Arc::new(wanted);
    let mut readers = JoinSet::new();
    while let Ok(permit) = reading.clone().acquire_owned().await
        && let Some(mut stream) = streams.accept().await
    {
        let out = out.clone();
        let wanted = wanted.clone();
        readers.spawn(async move {
            let _permit = permit;
            match read_wanted(&mut stream, &*wanted).await {
                Ok(Some(framed)) => {
                    let _ = out.send(framed).await;
                }
                Ok(None) => log::info!("sync: a chunk not asked for was refused"),
                Err(e) => log::info!("sync: a chunk was dropped: {e}"),
            }
        });
        while readers.try_join_next().is_some() {}
    }
    while readers.join_next().await.is_some() {}
}

/// The chunk a stream carries, read whole once `wanted` takes its header: None, its body unread, when it does not.
async fn read_wanted(input: &mut (impl AsyncRead + Unpin), wanted: &(impl Fn(&Header) -> bool + ?Sized)) -> io::Result<Option<Framed>> {
    let header = read_header(input).await?;
    if !wanted(&header) {
        return Ok(None);
    }
    read_body(input, header).await.map(Some)
}
