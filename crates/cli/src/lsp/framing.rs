//! LSP `Content-Length` framing over `serde_json::Value`.

use serde_json::Value;
use std::io::{self, Read, Write};

/// Reads and writes LSP's `Content-Length`-framed JSON-RPC messages, shared
/// by both directions of the proxy.
pub struct Framing;

impl Framing {
    /// Reads one framed message, or `Ok(None)` if `reader` is at EOF before
    /// any header bytes arrive.
    pub fn read_message<R: Read>(reader: &mut R) -> io::Result<Option<Value>> {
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
        let mut body = vec![0u8; content_length];
        reader.read_exact(&mut body)?;
        let value = serde_json::from_slice(&body)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        Ok(Some(value))
    }

    /// Reads one `\r\n`- or `\n`-terminated header line into `out`,
    /// excluding the terminator. Returns `false` only for an EOF with no
    /// bytes read at all, which signals a clean end of stream between
    /// messages.
    fn read_header_line<R: Read>(reader: &mut R, out: &mut Vec<u8>) -> io::Result<bool> {
        let mut byte = [0u8; 1];
        let mut saw_any = false;
        loop {
            match reader.read(&mut byte)? {
                0 => return Ok(saw_any),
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

    /// Writes one framed message to `writer`.
    pub fn write_message<W: Write>(writer: &mut W, message: &Value) -> io::Result<()> {
        let body = serde_json::to_vec(message)
            .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
        write!(writer, "Content-Length: {}\r\n\r\n", body.len())?;
        writer.write_all(&body)?;
        writer.flush()
    }
}
