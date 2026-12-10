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
//!
//! The cold first check is then broken down (`docs/lsp/spikes/cold-check.md`):
//! rheo's own phases, Typst's convergence iterations, the label index's cost
//! as a syntax scan and as a file written and read back, and the opened page
//! compiled alone against an evicted cache with the last check's ligaments.

use rheo_core::labels::LabelIndex;
use rheo_core::project::ProjectConfig;
use rheo_core::{
    Buffers, Build, BuildOptions, CastVertebra, CheckSession, FormatPlugin, PluginContext, Result,
    evict_compile_cache,
};
use std::collections::HashMap;
use std::fmt::Write as _;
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
    let page = match std::env::var_os("RHEO_CHECK_PAGE") {
        Some(rel) => root.join(rel),
        None => pages[0].clone(),
    };
    let text = std::fs::read_to_string(&page).unwrap();

    let opts = BuildOptions {
        formats: vec!["html".to_string()],
        ..Default::default()
    };
    let start = Instant::now();
    let build = Build::prepare(project, vec![Box::new(Html)], opts).unwrap();
    eprintln!("check-latency: prepare: {} ms", start.elapsed().as_millis());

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
    phases(&build, "first check");
    time("second check (empty buffers)", &Buffers::default());
    let edited: Buffers = [(page.clone(), format!("{text}\nbench edit\n"))]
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

    // The cold first check, again in this process: `comemo` evicted, so the
    // compile starts from nothing, then once more with Typst's
    // instrumentation on to split the compile into convergence iterations.
    evict_compile_cache(0);
    build.take_timing();
    time("evicted check (empty buffers)", &Buffers::default());
    phases(&build, "evicted check");
    #[cfg(feature = "timings")]
    {
        evict_compile_cache(0);
        typst_timing::enable();
        time("evicted check, instrumented", &Buffers::default());
        typst_timing::disable();
        let mut scanner = rheo_core::diagnostics::convergence::ConvergenceScanner::new();
        typst_timing::export_json(&mut scanner, |_| (String::new(), 0)).unwrap();
        eprintln!(
            "check-latency: evicted check iterations: {}",
            scanner.finish().unwrap_or_default()
        );
    }

    // What the label index costs to rebuild without a compile, and to keep:
    // the syntax-only scan `rheo lsp` seeds with, against the compiled index
    // written to a file and read back into a name-keyed map.
    let rel: Vec<String> = pages
        .iter()
        .map(|p| {
            p.strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let start = Instant::now();
    let scanned = LabelIndex::scanned(
        &root,
        rel.iter().map(|p| (p.as_str(), None)),
        &Buffers::default(),
    );
    eprintln!(
        "check-latency: syntax scan of {} pages: {} ms ({} labels)",
        rel.len(),
        start.elapsed().as_millis(),
        scanned.iter().count()
    );
    let (_, labels) = build.check(&Buffers::default()).unwrap();
    let start = Instant::now();
    let mut out = String::new();
    for label in labels.iter() {
        let (file, range) = label
            .site
            .as_ref()
            .map(|s| (s.file.to_string_lossy(), s.range.clone()))
            .unwrap_or_default();
        let page = label.page.as_ref().map(|h| h.as_str()).unwrap_or("");
        let _ = writeln!(
            out,
            "{}\t{page}\t{file}\t{}\t{}",
            label.name, range.start, range.end
        );
    }
    let file = std::env::temp_dir().join("rheo-check-latency-labels.tsv");
    std::fs::write(&file, &out).unwrap();
    let written = start.elapsed();
    let start = Instant::now();
    let read = std::fs::read_to_string(&file).unwrap();
    let loaded: HashMap<&str, Vec<&str>> = read
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some((fields.next()?, fields.collect()))
        })
        .collect();
    eprintln!(
        "check-latency: label file: {} labels, {} bytes, written in {} us, read back in {} us",
        loaded.len(),
        out.len(),
        written.as_micros(),
        start.elapsed().as_micros()
    );
    let _ = std::fs::remove_file(&file);

    // The opened page alone, cold: the session still holds the last check's
    // ligaments, so a fresh edit narrows to that page against an evicted cache.
    evict_compile_cache(0);
    let reopened: Buffers = [(page, format!("{text}\nbench reopen\n"))]
        .into_iter()
        .collect();
    narrowed("evicted, one page narrowed", &mut session, &reopened);
}

/// Logs and clears `build`'s accumulated phase timings, `phase=<name> ms=<n>`.
fn phases(build: &Build, label: &str) {
    let timing = build.take_timing();
    for (phase, elapsed) in timing.slowest(usize::MAX) {
        eprintln!(
            "check-latency: {label}: phase={phase} ms={}",
            elapsed.as_millis()
        );
    }
}
