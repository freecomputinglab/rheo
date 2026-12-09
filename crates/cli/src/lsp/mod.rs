//! `rheo lsp`: a language server for rheo projects, proxying a stock
//! `tinymist lsp` child over stdio. stdout carries protocol messages only;
//! logging goes to stderr.

mod framing;
mod proxy;
// The proxy rewrites documents through `synth` in a later change.
#[allow(dead_code)]
mod synth;

use rheo_core::Result;
use tracing::info;

/// Runs the language server on stdio until the tinymist child exits.
pub fn run() -> Result<()> {
    info!("starting the rheo language server");
    proxy::TinymistProxy::spawn()?.run()
}
