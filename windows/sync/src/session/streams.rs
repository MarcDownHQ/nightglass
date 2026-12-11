//! Chunk bodies between the host and a follower, each on a QUIC stream of its own beside the channel's messages.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use bytes::Bytes;
use tokio::sync::{Semaphore, mpsc};
use tokio::task::JoinSet;
use wyrmyon_link::Channel;

use crate::chunk::{Flow, Framed, read_chunk, write_chunk};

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

/// The chunks the other side sends on streams of their own, each into `out` once read whole.
pub(super) async fn incoming(channel: Arc<Channel>, out: mpsc::Sender<Framed>) {
    let reading = Arc::new(Semaphore::new(ARRIVED_MAX));
    let mut readers = JoinSet::new();
    while let Ok(permit) = reading.clone().acquire_owned().await
        && let Ok(Some(mut stream)) = channel.accept_stream().await
    {
        let out = out.clone();
        readers.spawn(async move {
            let _permit = permit;
            match read_chunk(&mut stream).await {
                Ok(framed) => {
                    let _ = out.send(framed).await;
                }
                Err(e) => log::info!("sync: a chunk was dropped: {e}"),
            }
        });
        while readers.try_join_next().is_some() {}
    }
    while readers.join_next().await.is_some() {}
}
