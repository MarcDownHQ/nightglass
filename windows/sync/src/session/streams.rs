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

#[cfg(test)]
mod tests {
    use std::pin::Pin;
    use std::sync::atomic::AtomicUsize;
    use std::task::{Context, Poll};
    use std::time::Duration;

    use tokio::io::{AsyncWriteExt, DuplexStream, ReadBuf, duplex};
    use tokio::sync::Mutex;

    use super::*;

    /// A chunk stream's header, as `write_chunk` writes it, for a body of `length`.
    fn header(id: i64, length: u32) -> Vec<u8> {
        [&[Flow::Repair as u8, 4][..], b"main", &id.to_be_bytes(), &length.to_be_bytes()].concat()
    }

    /// Counts what is read through it.
    struct Counted<R>(R, usize);

    impl<R: AsyncRead + Unpin> AsyncRead for Counted<R> {
        fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<io::Result<()>> {
            let before = buf.filled().len();
            let polled = Pin::new(&mut self.0).poll_read(cx, buf);
            self.1 += buf.filled().len() - before;
            polled
        }
    }

    #[tokio::test]
    async fn a_chunk_refused_by_its_header_is_dropped_with_its_body_unread() {
        let mut sent = header(2_000, 1_000);
        let length = sent.len();
        sent.extend_from_slice(&[0x47; 1_000]);
        let mut input = Counted(&sent[..], 0);
        assert_eq!(read_wanted(&mut input, &|h: &Header| h.id != 2_000).await.unwrap(), None);
        assert_eq!(input.1, length, "the header only");
        let mut input = Counted(&sent[..], 0);
        let framed = read_wanted(&mut input, &|h: &Header| h.id == 2_000).await.unwrap().unwrap();
        assert_eq!((framed.id, framed.body.len(), input.1), (2_000, 1_000, sent.len()));
    }

    /// Streams handed over one by one, each accepted counted.
    struct Handed {
        streams: Mutex<mpsc::Receiver<DuplexStream>>,
        accepted: AtomicUsize,
    }

    impl Streams for Handed {
        type Stream = DuplexStream;

        async fn accept(&self) -> Option<DuplexStream> {
            let stream = self.streams.lock().await.recv().await;
            self.accepted.fetch_add(1, Ordering::SeqCst);
            stream
        }
    }

    #[tokio::test]
    async fn a_side_s_chunks_are_read_a_few_at_a_time() {
        let (hand, streams) = mpsc::channel(8);
        let handed = Arc::new(Handed { streams: Mutex::new(streams), accepted: AtomicUsize::new(0) });
        let (out, mut arrived) = mpsc::channel(8);
        let reading = tokio::spawn(incoming(handed.clone(), 2, |_| true, out));
        let mut writers = Vec::new();
        for id in 0..5 {
            let (mut writer, reader) = duplex(1 << 12);
            writer.write_all(&header(id, 4)).await.unwrap();
            hand.send(reader).await.unwrap();
            writers.push(writer);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(handed.accepted.load(Ordering::SeqCst), 2, "the others wait their turn");
        writers[0].write_all(b"main").await.unwrap();
        assert_eq!(arrived.recv().await.unwrap().id, 0);
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(handed.accepted.load(Ordering::SeqCst), 3, "one read, one more taken");
        reading.abort();
    }
}
