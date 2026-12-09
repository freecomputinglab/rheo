//! JSON-RPC transport to and from the `tinymist` subprocess.

#[allow(dead_code)]
mod cursor;
#[allow(dead_code)]
mod labels;
#[allow(dead_code)]
mod positions;
#[allow(dead_code)]
mod reload;

use super::framing::Framing;
use rheo_core::{Result, RheoError};
use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::thread;
use tracing::debug;

/// Owns the `tinymist` child process and pumps LSP messages between it and
/// this process's own stdio, unchanged in both directions.
pub struct TinymistProxy {
    child: Child,
}

impl TinymistProxy {
    /// Spawns `tinymist lsp` with piped stdin, stdout and stderr.
    pub fn spawn() -> Result<Self> {
        let child = Command::new("tinymist")
            .arg("lsp")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| match err.kind() {
                io::ErrorKind::NotFound => RheoError::ProjectConfig {
                    message: "`tinymist` was not found on PATH; `rheo lsp` proxies it".into(),
                },
                _ => RheoError::io(err, "spawning `tinymist lsp`"),
            })?;
        debug!(pid = child.id(), "spawned tinymist");
        Ok(Self { child })
    }

    /// Runs the proxy to completion: pumps editor stdin to the child, the
    /// child's stdout back to editor stdout, and drains the child's stderr,
    /// each on its own thread, until the child exits.
    pub fn run(mut self) -> Result<()> {
        let mut child_stdin = self
            .child
            .stdin
            .take()
            .expect("child spawned with piped stdin");
        let mut child_stdout = self
            .child
            .stdout
            .take()
            .expect("child spawned with piped stdout");
        let mut child_stderr = self
            .child
            .stderr
            .take()
            .expect("child spawned with piped stderr");

        let stdin_pump = thread::spawn(move || {
            let mut editor_stdin = io::stdin().lock();
            Self::pump(&mut editor_stdin, &mut child_stdin)
        });
        let stdout_pump = thread::spawn(move || {
            let mut editor_stdout = io::stdout().lock();
            Self::pump(&mut child_stdout, &mut editor_stdout)
        });
        let stderr_drain = thread::spawn(move || {
            let mut editor_stderr = io::stderr().lock();
            io::copy(&mut child_stderr, &mut editor_stderr).map(|_| ())
        });

        let status = self
            .child
            .wait()
            .map_err(|err| RheoError::io(err, "waiting for tinymist"))?;

        // The child's own pipes are now closed, so each pump sees EOF on its
        // read side and returns on its own; joining just surfaces I/O errors
        // and guarantees this call does not return before they finish.
        let io_ctx = |err| RheoError::io(err, "proxying LSP traffic");
        stdin_pump
            .join()
            .expect("stdin pump thread panicked")
            .map_err(io_ctx)?;
        stdout_pump
            .join()
            .expect("stdout pump thread panicked")
            .map_err(io_ctx)?;
        stderr_drain
            .join()
            .expect("stderr drain thread panicked")
            .map_err(io_ctx)?;

        if !status.success() {
            return Err(RheoError::ProjectConfig {
                message: format!("tinymist exited with {status}"),
            });
        }
        Ok(())
    }

    /// Forwards framed messages read from `from` to `to`, one at a time,
    /// until `from` reaches a clean EOF between messages.
    fn pump<R: Read, W: Write>(from: &mut R, to: &mut W) -> io::Result<()> {
        while let Some(message) = Framing::read_message(from)? {
            Framing::write_message(to, &message)?;
        }
        Ok(())
    }
}
