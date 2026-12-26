//! Integration test: `rheo` forwards LSP messages verbatim to and from a
//! real `tinymist` child process.

use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

#[path = "lsp_session/framing.rs"]
mod framing;
use framing::{read_message, write_message};

/// Kills the wrapped process on drop, so a failing assertion in this test
/// never leaves `rheo` (or the `tinymist` grandchild it owns) running.
struct KillOnDrop(Child);

impl Drop for KillOnDrop {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn passes_initialize_through_to_tinymist() {
    // The embedded copy is whatever RHEO_BUNDLED_TINYMIST named at build time,
    // which may be a stub that only forwards to PATH.
    let probe = if cfg!(feature = "bundled-tinymist") {
        option_env!("RHEO_BUNDLED_TINYMIST").unwrap_or("tinymist")
    } else {
        "tinymist"
    };
    let works = Command::new(probe)
        .arg("--version")
        .output()
        .is_ok_and(|out| out.status.success());
    if !works {
        eprintln!("skipping: no working tinymist to spawn");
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
