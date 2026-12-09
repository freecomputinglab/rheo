//! Times `Build::check` on a real project. Ignored, and inert without
//! `RHEO_CHECK_BENCH`, so `cargo test` stays fast and machine-independent:
//!
//! `RHEO_CHECK_BENCH=<project> cargo test --release -p rheo-core --test check_latency -- --ignored --nocapture`
//!
//! The narrowed path (`Build::check_in`, which needs `[watch] narrow` in the
//! project) is timed on the same edit after a first check seeds its session.
//!
//! `RHEO_CHECK_PAGE` (a path relative to the project) picks the page edited in
//! the third check; by default it is the first `.typ` file under the content
//! directory with no path component that starts with `_` or `.`.

use rheo_core::project::ProjectConfig;
use rheo_core::{
    Buffers, Build, BuildOptions, CastVertebra, CheckSession, FormatPlugin, PluginContext, Result,
};
use std::path::PathBuf;
use std::time::Instant;

/// Stands in for the HTML plugin, which lives in a crate that depends on this
/// one; `check` compiles the bundle and never reaches `compile`.
struct Html;

impl FormatPlugin for Html {
    fn name(&self) -> &'static str {
        "html"
    }

    fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
        Ok(())
    }
}

#[test]
#[ignore = "needs RHEO_CHECK_BENCH=<project dir>"]
fn check_latency() {
    let Some(dir) = std::env::var_os("RHEO_CHECK_BENCH") else {
        return;
    };
    let project = ProjectConfig::from_path(&PathBuf::from(dir), None).unwrap();
    let root = project.root.clone();
    let content = project
        .config
        .resolve_content_dir(&root)
        .unwrap_or_else(|| root.clone());
    let page = match std::env::var_os("RHEO_CHECK_PAGE") {
        Some(rel) => root.join(rel),
        None => {
            let mut pages: Vec<PathBuf> = walkdir::WalkDir::new(&content)
                .into_iter()
                .filter_map(|e| e.ok())
                .map(|e| e.into_path())
                .filter(|p| {
                    p.extension().is_some_and(|x| x == "typ")
                        && !p
                            .strip_prefix(&content)
                            .unwrap()
                            .components()
                            .any(|c| c.as_os_str().to_string_lossy().starts_with(['_', '.']))
                })
                .collect();
            pages.sort();
            pages.remove(0)
        }
    };
    let text = std::fs::read_to_string(&page).unwrap();

    let opts = BuildOptions {
        formats: vec!["html".to_string()],
        ..Default::default()
    };
    let build = Build::prepare(project, vec![Box::new(Html)], opts).unwrap();

    let time = |label: &str, buffers: &Buffers| {
        let start = Instant::now();
        let checked = build.check(buffers).unwrap();
        eprintln!(
            "check-latency: {label}: {} ms ({} labels)",
            start.elapsed().as_millis(),
            checked.1.iter().count()
        );
    };
    eprintln!("check-latency: page={}", page.display());
    time("first check (empty buffers)", &Buffers::default());
    time("second check (empty buffers)", &Buffers::default());
    let edited: Buffers = [(page, format!("{text}\nbench edit\n"))]
        .into_iter()
        .collect();
    time("third check (one page edited)", &edited);

    let mut session = CheckSession::default();
    let narrowed = |label: &str, session: &mut CheckSession, buffers: &Buffers| {
        let start = Instant::now();
        let checked = build.check_in(session, buffers).unwrap();
        eprintln!(
            "check-latency: {label}: {} ms ({} labels, {:?})",
            start.elapsed().as_millis(),
            checked.1.iter().count(),
            session.last()
        );
    };
    narrowed("session first check", &mut session, &Buffers::default());
    narrowed("session edited check", &mut session, &edited);
}
