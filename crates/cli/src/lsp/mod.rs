//! `rheo lsp`: a language server for rheo projects, proxying a stock
//! `tinymist lsp` child over stdio. stdout carries protocol messages only;
//! logging goes to stderr.
//!
//! The process the editor starts is a router ([`router`]): it serves every
//! rheo project under the editor's workspace by starting one child `rheo lsp`
//! per project, the first time a document in it opens, and routing each
//! message by its document's project. A child (marked by
//! [`router::CHILD_ENV`]) is the single-project proxy.

pub(crate) mod diagnostics;
mod follow;
mod framing;
mod proxy;
mod root;
mod router;
// The proxy rewrites documents through `synth` in a later change.
#[allow(dead_code)]
mod synth;
mod tinymist;
pub(crate) mod uri;

use rheo_core::Result;
use root::ProjectRoot;
use std::path::Path;
use tracing::info;

/// Runs the language server on stdio: the router over per-project children,
/// or, in a child the router started, the single-project proxy.
pub fn run() -> Result<()> {
    if std::env::var_os(router::CHILD_ENV).is_some() {
        run_project()
    } else {
        router::run()
    }
}

/// Runs the single-project proxy on stdio until the tinymist children exit,
/// serving the rheo project at or above the working directory, if any.
fn run_project() -> Result<()> {
    info!("starting the rheo language server");
    let cwd = std::env::current_dir()
        .map_err(|err| rheo_core::RheoError::io(err, "reading the working directory"))?;
    let root = ProjectRoot::find(&cwd);
    proxy::TinymistProxy::spawn(root.as_deref())?.run()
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
