//! A chunk's body on a stream of its own beside the channel's messages: a small header (what it is for, the view, the
//! chunk's id and the body's length, big-endian), then the body. One chunk per stream.

use std::io;

use bytes::Bytes;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// Larger chunks are refused: no HLS segment of a live channel comes near.
pub const CHUNK_MAX: usize = 32 << 20;

/// What a chunk is sent for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// A view the host passes on to a follower that cannot open it.
    Restream = 0,
    /// A chunk a member's relay could not fetch in time, sent back by another.
    Repair = 1,
}

/// What a chunk stream carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Framed {
    pub flow: Flow,
    pub view: String,
    pub id: i64,
    pub body: Bytes,
}

/// What a chunk stream says before the body: what it is for, and how long the body is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Header {
    pub flow: Flow,
    pub view: String,
    pub id: i64,
    pub length: usize,
}

fn invalid(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_owned())
}

/// Writes one chunk and shuts the stream's writing down.
pub async fn write_chunk(out: &mut (impl AsyncWrite + Unpin), flow: Flow, view: &str, id: i64, body: &[u8]) -> io::Result<()> {
    let name = u8::try_from(view.len()).map_err(|_| invalid("view id too long"))?;
    let length = u32::try_from(body.len()).ok().filter(|&l| l as usize <= CHUNK_MAX).ok_or_else(|| invalid("chunk too large"))?;
    let mut header = Vec::with_capacity(2 + view.len() + 12);
    header.push(flow as u8);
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
    let header = read_header(input).await?;
    read_body(input, header).await
}

/// Reads a chunk stream's header, the body left unread.
pub async fn read_header(input: &mut (impl AsyncRead + Unpin)) -> io::Result<Header> {
    let flow = match input.read_u8().await? {
        0 => Flow::Restream,
        1 => Flow::Repair,
        _ => return Err(invalid("unknown flow")),
    };
    let name = usize::from(input.read_u8().await?);
    let mut view = vec![0; name];
    input.read_exact(&mut view).await?;
    let view = String::from_utf8(view).map_err(|_| invalid("view id not UTF-8"))?;
    let id = input.read_i64().await?;
    let length = input.read_u32().await? as usize;
    if length > CHUNK_MAX {
        return Err(invalid("chunk too large"));
    }
    Ok(Header { flow, view, id, length })
}

/// Reads the body `header` announced.
pub async fn read_body(input: &mut (impl AsyncRead + Unpin), header: Header) -> io::Result<Framed> {
    let Header { flow, view, id, length } = header;
    let mut body = Vec::new();
    input.take(length as u64).read_to_end(&mut body).await?;
    if body.len() != length {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(Framed { flow, view, id, body: body.into() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_chunk_comes_back_as_written() {
        let (mut a, mut b) = tokio::io::duplex(1 << 16);
        let body: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let sent = body.clone();
        let writer = tokio::spawn(async move { write_chunk(&mut a, Flow::Repair, "tile2", 1_765_000_000_000, &sent).await });
        let framed = read_chunk(&mut b).await.unwrap();
        writer.await.unwrap().unwrap();
        assert_eq!(framed, Framed { flow: Flow::Repair, view: "tile2".into(), id: 1_765_000_000_000, body: body.into() });
    }

    #[tokio::test]
    async fn the_header_is_small_and_big_endian() {
        let mut out = Vec::new();
        write_chunk(&mut out, Flow::Restream, "main", 258, b"ts").await.unwrap();
        assert_eq!(out, [&[0u8, 4][..], b"main", &258i64.to_be_bytes(), &2u32.to_be_bytes(), b"ts"].concat());
    }

    #[tokio::test]
    async fn a_cut_or_oversized_chunk_is_an_error() {
        let mut whole = Vec::new();
        write_chunk(&mut whole, Flow::Restream, "main", 1, &[0x47; 1000]).await.unwrap();
        assert_eq!(read_chunk(&mut &whole[..whole.len() - 1]).await.unwrap_err().kind(), io::ErrorKind::UnexpectedEof);
        let mut short = vec![Flow::Restream as u8, 4];
        short.extend_from_slice(b"main");
        short.extend_from_slice(&1i64.to_be_bytes());
        short.extend_from_slice(&u32::try_from(CHUNK_MAX).unwrap().to_be_bytes());
        short.extend_from_slice(b"ts");
        assert_eq!(read_chunk(&mut &short[..]).await.unwrap_err().kind(), io::ErrorKind::UnexpectedEof, "a length announced is not taken on trust");
        let mut huge = vec![Flow::Restream as u8, 4];
        huge.extend_from_slice(b"main");
        huge.extend_from_slice(&1i64.to_be_bytes());
        huge.extend_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(read_chunk(&mut &huge[..]).await.unwrap_err().kind(), io::ErrorKind::InvalidData);
        assert!(write_chunk(&mut Vec::new(), Flow::Restream, &"v".repeat(256), 1, b"").await.is_err());
        assert!(read_chunk(&mut &[2u8, 0][..]).await.is_err(), "an unknown flow");
    }
}
