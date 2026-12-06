use serde_json::Value;
use std::{io, mem};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

/// Bounded newline reader. Its partial frame survives a cancelled read future.
pub struct FrameReader<R> {
    reader: R,
    partial: Vec<u8>,
    max: usize,
}

impl<R: AsyncBufRead + Unpin> FrameReader<R> {
    pub fn new(reader: R, max: usize) -> Self {
        Self {
            reader,
            partial: Vec::new(),
            max,
        }
    }

    pub async fn next(&mut self) -> io::Result<Option<Vec<u8>>> {
        loop {
            let chunk = self.reader.fill_buf().await?;
            if chunk.is_empty() {
                return if self.partial.is_empty() {
                    Ok(None)
                } else {
                    Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "partial MCP frame at EOF",
                    ))
                };
            }

            let newline = chunk.iter().position(|byte| *byte == b'\n');
            let end = newline.unwrap_or(chunk.len());
            if end > self.max.saturating_sub(self.partial.len()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "MCP frame exceeds byte limit",
                ));
            }
            self.partial.extend_from_slice(&chunk[..end]);
            self.reader.consume(end + usize::from(newline.is_some()));
            if newline.is_some() {
                let mut frame = mem::take(&mut self.partial);
                if frame.last() == Some(&b'\r') {
                    frame.pop();
                }
                return Ok(Some(frame));
            }
        }
    }
}

pub async fn write_frame(
    writer: &mut (impl AsyncWrite + Unpin),
    message: &Value,
    max: usize,
) -> io::Result<()> {
    let bytes = serde_json::to_vec(message)?;
    if bytes.len() > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "outgoing frame exceeds byte limit",
        ));
    }
    writer.write_all(&bytes).await?;
    writer.write_all(b"\n").await?;
    writer.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::BufReader;

    #[test]
    fn handles_fragmented_and_coalesced_frames() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let mut reader =
                    FrameReader::new(BufReader::with_capacity(2, &b"{\"a\":1}\r\n{}\n"[..]), 16);
                assert_eq!(reader.next().await.unwrap().unwrap(), b"{\"a\":1}");
                assert_eq!(reader.next().await.unwrap().unwrap(), b"{}");
                assert!(reader.next().await.unwrap().is_none());
            });
    }

    #[test]
    fn rejects_oversized_and_partial_frames() {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(async {
                let mut oversized =
                    FrameReader::new(BufReader::with_capacity(2, &b"1234\n"[..]), 3);
                assert_eq!(
                    oversized.next().await.unwrap_err().kind(),
                    io::ErrorKind::InvalidData
                );
                let mut partial = FrameReader::new(BufReader::new(&b"{}"[..]), 3);
                assert_eq!(
                    partial.next().await.unwrap_err().kind(),
                    io::ErrorKind::UnexpectedEof
                );
            });
    }
}
