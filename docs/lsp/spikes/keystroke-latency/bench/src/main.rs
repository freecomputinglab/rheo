//! Times the three re-synthesis costs a `rheo lsp` keystroke can pay, and
//! dumps inline-mode text for the tinymist round trips.
//!
//!   keystroke-bench analyzer <root> <page-rel-content> <n>
//!       RheoProject::open (x3), then ::synthesize and ::synthesize_buffer (xN).
//!       <root> must hold `content/`: RheoProject hardcodes it.
//!   keystroke-bench inline <project> <page-rel-project> <n> [<dump-dir>]
//!       Build::prepare (x3), then Build::synthesize_for_lsp for the page and
//!       for `rheo_spine.typ` (xN each). With <dump-dir>, writes the inline
//!       text of rheo_spine.typ and of every file it #includes under it.
//!
//! Every timing is one JSON line on stdout: {"op":..,"ms":..}.

#[path = "../../../../../../crates/cli/src/lsp/synth.rs"]
#[allow(dead_code)]
mod synth;

use rheo_core::project::ProjectConfig;
use rheo_core::{Build, BuildOptions};
use std::path::{Path, PathBuf};
use std::time::Instant;

fn timed<T>(op: &str, f: impl FnOnce() -> T) -> T {
    let t = Instant::now();
    let out = f();
    println!(
        "{{\"op\":\"{op}\",\"ms\":{:.3}}}",
        t.elapsed().as_secs_f64() * 1e3
    );
    out
}

fn analyzer(root: &Path, page: &str, n: usize) {
    let mut project = None;
    for _ in 0..3 {
        project = Some(timed("open", || synth::RheoProject::open(root).unwrap()));
    }
    let project = project.unwrap();
    for _ in 0..n {
        timed("synthesize", || project.synthesize(page).unwrap());
    }
    let mut body = std::fs::read_to_string(root.join("content").join(page)).unwrap();
    for i in 0..n {
        body.push_str(&format!("x{i}"));
        timed("synthesize_buffer", || {
            project.synthesize_buffer(page, &body).unwrap()
        });
    }
}

fn prepare(root: &Path) -> Build {
    let project = ProjectConfig::from_path(root, None).unwrap();
    let opts = BuildOptions {
        formats: vec!["html".into()],
        ..Default::default()
    };
    Build::prepare(project, vec![Box::new(rheo_html::HtmlPlugin)], opts).unwrap()
}

fn inline(root: &Path, page: &str, n: usize, dump: Option<PathBuf>) {
    let mut build = None;
    for _ in 0..3 {
        build = Some(timed("prepare", || prepare(root)));
    }
    let build = build.unwrap();
    for _ in 0..n {
        timed("synthesize_for_lsp_page", || {
            build.synthesize_for_lsp("html", page).unwrap()
        });
    }
    for _ in 0..n {
        timed("synthesize_for_lsp_bundle", || {
            build.synthesize_for_lsp("html", "rheo_spine.typ").unwrap()
        });
    }
    let Some(dump) = dump else { return };
    let bundle = build.synthesize_for_lsp("html", "rheo_spine.typ").unwrap();
    write(&dump, "rheo_spine.typ", &bundle.text);
    let page_text = build.synthesize_for_lsp("html", page).unwrap();
    write(&dump, page, &page_text.text);
    for inc in includes(&bundle.text) {
        let t = Instant::now();
        match build.synthesize_for_lsp("html", &inc) {
            Ok(p) => write(&dump, &inc, &p.text),
            Err(e) => eprintln!("dump {inc}: {e}"),
        }
        eprintln!("dumped {inc} in {:?}", t.elapsed());
    }
}

/// Project-relative paths the bundle main `#include`s, plus rheo's own
/// virtual `/typ/` templates (served from memory, no file on disk).
fn includes(bundle: &str) -> Vec<String> {
    let mut out: Vec<String> = bundle
        .lines()
        .filter_map(|l| l.trim().split_once("include \"").map(|(_, r)| r))
        .filter_map(|r| r.split_once('"').map(|(p, _)| p.trim_start_matches('/')))
        .map(str::to_string)
        .collect();
    out.extend(["typ/rheo.typ".into(), "typ/metadata.typ".into()]);
    out
}

fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: usize = args[4].parse().unwrap();
    match args[1].as_str() {
        "analyzer" => analyzer(Path::new(&args[2]), &args[3], n),
        "inline" => inline(
            Path::new(&args[2]),
            &args[3],
            n,
            args.get(5).map(PathBuf::from),
        ),
        other => panic!("unknown mode {other}"),
    }
}
