//! LSP `Content-Length` framing over `serde_json::Value`.

use serde_json::Value;
use std::io::{self, Read, Write};

/// Far above any real LSP message, so a larger header is a broken or hostile peer.
const MAX_CONTENT_LENGTH: usize = 256 * 1024 * 1024;

/// One framed message: parsed JSON, or the body bytes when they are not JSON,
/// which a forwarder passes on untouched.
pub enum Frame {
    Message(Value),
    Raw(Vec<u8>),
}

/// Reads and writes LSP's `Content-Length`-framed JSON-RPC messages, shared
/// by both directions of the proxy.
pub struct Framing;

impl Framing {
    /// Reads one framed message, or `Ok(None)` if `reader` is at EOF before
    /// any header bytes arrive. A body that is not JSON comes back as
    /// [`Frame::Raw`] rather than an error.
    pub fn read_frame<R: Read>(reader: &mut R) -> io::Result<Option<Frame>> {
        let mut content_length: Option<usize> = None;
        let mut header = Vec::new();
        loop {
            header.clear();
            if !Self::read_header_line(reader, &mut header)? {
                return Ok(None);
            }
            if header.is_empty() {
                break;
            }
            let line = String::from_utf8_lossy(&header);
            if let Some(value) = line.strip_prefix("Content-Length:") {
                let parsed = value.trim().parse().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "invalid Content-Length header")
                })?;
                content_length = Some(parsed);
            }
            // Any other header (e.g. Content-Type) is parsed off the stream
            // and otherwise ignored.
        }
        let content_length = content_length.ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "message has no Content-Length header",
            )
        })?;
        if content_length > MAX_CONTENT_LENGTH {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "Content-Length {content_length} exceeds the {MAX_CONTENT_LENGTH} byte limit"
                ),
            ));
        }
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body)?;
        Ok(Some(match serde_json::from_slice(&body) {
            Ok(value) => Frame::Message(value),
            Err(_) => Frame::Raw(body),
        }))
    }

    /// Reads one `\r\n`- or `\n`-terminated header line into `out`,
    /// excluding the terminator. Returns `false` only for an EOF with no
    /// bytes read at all, which signals a clean end of stream between
    /// messages. EOF part-way through a line is `UnexpectedEof`.
    fn read_header_line<R: Read>(reader: &mut R, out: &mut Vec<u8>) -> io::Result<bool> {
        let mut byte = [0u8; 1];
        let mut saw_any = false;
        loop {
            match reader.read(&mut byte)? {
                0 if saw_any => {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "peer closed in the middle of a header line",
                    ));
                }
                0 => return Ok(false),
                _ => {
                    saw_any = true;
                    if byte[0] == b'\n' {
                        if out.last() == Some(&b'\r') {
                            out.pop();
                        }
                        return Ok(true);
                    }
                    out.push(byte[0]);
                }
            }
        }
    }

    /// Writes one frame of `body` bytes to `writer`.
    pub fn write_raw<W: Write>(writer: &mut W, body: &[u8]) -> io::Result<()> {
        // One buffer, one write: a writer that dies mid-frame must not leave
        // the peer a bare header.
        let mut frame = format!("Content-Length: {}\r\n\r\n", body.len()).into_bytes();
        frame.extend_from_slice(body);
        writer.write_all(&frame)?;
        writer.flush()
    }

    /// Writes one framed message to `writer`.
    pub fn write_message<W: Write>(writer: &mut W, message: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(message)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        Self::write_raw(writer, &body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn an_oversized_content_length_is_an_error() {
        let mut reader = Cursor::new(b"Content-Length: 99999999999999\r\n\r\n".to_vec());
        assert!(Framing::read_frame(&mut reader).is_err());
    }

    #[test]
    fn a_header_cut_off_by_eof_is_unexpected_eof() {
        let mut reader = Cursor::new(b"Content-Length: ".to_vec());
        let err = Framing::read_frame(&mut reader).err().expect("error");
        assert_eq!(err.kind(), io::ErrorKind::UnexpectedEof);
    }

    #[test]
    fn a_frame_is_written_in_one_write() {
        struct Counting(usize, Vec<u8>);
        impl Write for Counting {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                self.0 += 1;
                self.1.extend_from_slice(buf);
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut w = Counting(0, Vec::new());
        Framing::write_raw(&mut w, b"{}").unwrap();
        assert_eq!(w.0, 1);
        assert_eq!(w.1, b"Content-Length: 2\r\n\r\n{}");
    }
}
