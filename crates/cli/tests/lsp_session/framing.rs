//! LSP base-protocol framing over `serde_json::Value`, shared by the `rheo lsp` tests.
#![allow(dead_code)]

use std::io::{Read, Write};

pub fn write_message(writer: &mut impl Write, message: &serde_json::Value) {
    let body = serde_json::to_vec(message).expect("serialize message");
    write!(writer, "Content-Length: {}\r\n\r\n", body.len()).expect("write header");
    writer.write_all(&body).expect("write body");
    writer.flush().expect("flush");
}

/// Reads one framed message; `None` on EOF before a header starts.
pub fn try_read_message(reader: &mut impl Read) -> Option<serde_json::Value> {
    let mut content_length = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        if !read_header_line(reader, &mut line) {
            return None;
        }
        if line.is_empty() {
            break;
        }
        let text = String::from_utf8_lossy(&line);
        if let Some(value) = text.strip_prefix("Content-Length:") {
            content_length = Some(value.trim().parse::<usize>().expect("valid Content-Length"));
        }
    }
    let content_length = content_length.expect("response carries a Content-Length header");
    let mut body = vec![0u8; content_length];
    reader
        .read_exact(&mut body)
        .expect("read full message body");
    Some(serde_json::from_slice(&body).expect("response body is valid JSON"))
}

pub fn read_message(reader: &mut impl Read) -> serde_json::Value {
    try_read_message(reader).expect("stream ended before a message")
}

fn read_header_line(reader: &mut impl Read, out: &mut Vec<u8>) -> bool {
    let mut byte = [0u8; 1];
    loop {
        if reader.read_exact(&mut byte).is_err() {
            return false;
        }
        if byte[0] == b'\n' {
            if out.last() == Some(&b'\r') {
                out.pop();
            }
            return true;
        }
        out.push(byte[0]);
    }
}
