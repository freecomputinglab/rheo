//! `rheo lsp`: a language server for rheo projects, proxying a stock
//! `tinymist lsp` child over stdio. stdout carries protocol messages only;
//! logging goes to stderr.

mod framing;
mod proxy;
mod root;
// The proxy rewrites documents through `synth` in a later change.
#[allow(dead_code)]
mod synth;

use rheo_core::Result;
use root::ProjectRoot;
use std::path::Path;
use tracing::info;

/// Runs the language server on stdio until the tinymist child exits.
pub fn run() -> Result<()> {
    info!("starting the rheo language server");
    proxy::TinymistProxy::spawn()?.run()
}

/// Prints the project root for `path`; returns whether one was found.
pub fn print_root(path: &Path) -> bool {
    match ProjectRoot::find(path) {
        Some(root) => {
            println!("{}", root.display());
            true
        }
        None => {
            println!(
                "no rheo project (rheo.toml) found at or above {}",
                path.display()
            );
            false
        }
    }
}
