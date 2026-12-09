//! Integration test: `rheo` forwards LSP messages verbatim to and from a
//! real `tinymist` child process.

use std::io::{Read, Write};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Kills the wrapped process on drop, so a failing assertion in this test
/// never leaves `rheo` (or the `tinymist` grandchild it owns) running.
struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn write_message(writer: &mut impl Write, message: &serde_json::Value) {
    let body = serde_json::to_vec(message).expect("serialize message");
    write!(writer, "Content-Length: {}\r\n\r\n", body.len()).expect("write header");
    writer.write_all(&body).expect("write body");
    writer.flush().expect("flush");
}

fn read_message(reader: &mut impl Read) -> serde_json::Value {
    let mut content_length = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        read_header_line(reader, &mut line);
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
    serde_json::from_slice(&body).expect("response body is valid JSON")
}

fn read_header_line(reader: &mut impl Read, out: &mut Vec<u8>) {
    let mut byte = [0u8; 1];
    loop {
        reader.read_exact(&mut byte).expect("read header byte");
        if byte[0] == b'\n' {
            if out.last() == Some(&b'\r') {
                out.pop();
            }
            return;
        }
        out.push(byte[0]);
    }
}

#[test]
fn passes_initialize_through_to_tinymist() {
    if Command::new("tinymist").arg("--version").output().is_err() {
        eprintln!("skipping: `tinymist` is not on PATH");
        return;
    }
    let mut child = Command::new(env!("CARGO_BIN_EXE_rheo"))
        .arg("lsp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn rheo");

    let mut stdin = child.stdin.take().expect("piped stdin");
    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut guard = KillOnDrop(child);

    let initialize = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "initialize",
        "params": {
            "processId": null,
            "rootUri": null,
            "capabilities": {},
        },
    });
    write_message(&mut stdin, &initialize);

    let response = read_message(&mut stdout);
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], 1);
    assert!(
        response["result"]["capabilities"].is_object(),
        "expected result.capabilities in {response}"
    );

    let shutdown = serde_json::json!({
        "jsonrpc": "2.0",
        "id": 2,
        "method": "shutdown",
    });
    write_message(&mut stdin, &shutdown);
    let _ = read_message(&mut stdout);

    let exit = serde_json::json!({
        "jsonrpc": "2.0",
        "method": "exit",
    });
    write_message(&mut stdin, &exit);

    // Close our ends so rheo's own stdin/stdout pumps see EOF once
    // tinymist has finished with them.
    drop(stdin);
    drop(stdout);

    let deadline = Instant::now() + Duration::from_secs(10);
    let status = loop {
        if let Some(status) = guard.0.try_wait().expect("try_wait") {
            break status;
        }
        assert!(
            Instant::now() < deadline,
            "rheo did not exit within 10s of the exit notification"
        );
        std::thread::sleep(Duration::from_millis(20));
    };

    assert!(status.success(), "rheo exited with {status}");
}
