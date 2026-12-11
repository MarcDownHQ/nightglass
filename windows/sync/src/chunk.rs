//! A chunk's body on a stream of its own beside the channel's messages: a small header (the view, the chunk's id
//! and the body's length, big-endian), then the body. One chunk per stream.

use std::io;

use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Larger chunks are refused: no HLS segment of a live channel comes near.
pub const CHUNK_MAX: usize = 32 << 20;

/// What a chunk stream carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framed {
    pub view: String,
    pub id: i64,
    pub body: Vec<u8>,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// Writes one chunk and shuts the stream's writing down.
pub async fn write_chunk(out: &mut (impl AsyncWrite + Unpin), view: &str, id: i64, body: &[u8]) -> io::Result<()> {
    let name = u8::try_from(view.len()).map_err(|_| invalid("view id too long"))?;
    let length = u32::try_from(body.len()).ok().filter(|&l| l as usize <= CHUNK_MAX).ok_or_else(|| invalid("chunk too large"))?;
    let mut header = Vec::with_capacity(1 + view.len() + 12);
    header.push(name);
    header.extend_from_slice(view.as_bytes());
    header.extend_from_slice(&id.to_be_bytes());
    header.extend_from_slice(&length.to_be_bytes());
    out.write_all(&header).await?;
    out.write_all(body).await?;
    out.shutdown().await
}

/// Reads the one chunk a stream carries.
pub async fn read_chunk(input: &mut (impl AsyncRead + Unpin)) -> io::Result<Framed> {
    let name = usize::from(input.read_u8().await?);
    let mut view = vec![0; name];
    input.read_exact(&mut view).await?;
    let view = String::from_utf8(view).map_err(|_| invalid("view id not UTF-8"))?;
    let id = input.read_i64().await?;
    let length = input.read_u32().await? as usize;
    if length > CHUNK_MAX {
        return Err(invalid("chunk too large"));
    }
    let mut body = vec![0; length];
    input.read_exact(&mut body).await?;
    Ok(Framed { view, id, body })
}
