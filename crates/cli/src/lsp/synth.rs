//! Turning an author's buffer into the Typst text rheo would compile, plus
//! the line delta to undo it.
//!
//! rheo prepends a whole-line-terminated prefix (a `target()` polyfill, the
//! `rheo-context()` binding, index helpers, and the project's `[spine]
//! prelude`) to every vertebra's own source, and appends a metadata beacon
//! after it — see `SourceInjector::vertebra` in rheo-core. Because every
//! prepended segment ends at a line boundary, the author's own text keeps its
//! columns exactly and is displaced by a whole number of lines: that number is
//! the "line delta" [`SynthesizedPage`] carries.
//!
//! This module asks a real [`RheoWorld`] for the synthesized text rather than
//! reassembling the injection itself, so the two can never drift apart. It
//! can only attribute positions inside a page's own body: a position landing
//! in the prelude or in marrow is not addressable here, because rheo-core's
//! `SourceMap` (which could resolve it) is `pub(crate)` there.

use rheo_core::reticulate::spine::FormatContext;
use rheo_core::reticulate::{SpineLayout, SpineScan, VirtualSpine};
use rheo_core::world::{RheoWorld, WorldSpec};
use rheo_core::{Result, RheoError};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use typst::World;
use typst::syntax::{RootedPath, VirtualPath, VirtualRoot};

/// The output format this module synthesizes pages for. An LSP always wants
/// rheo's HTML view of a project, so this is the only target built today.
const FORMAT: &str = "html";

/// One loaded rheo project: its root and the [`RheoWorld`] built over its
/// `content/` spine, ready to synthesize any vertebra's compiled Typst text.
pub struct RheoProject {
    root: PathBuf,
    world: RheoWorld,
    bundle_text: String,
}

impl RheoProject {
    /// Load the project rooted at `root`: scan `root/content` for its spine
    /// and build the `html`-target world every [`Self::synthesize`] call
    /// reads from.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_path_buf();
        let content = root.join("content");

        let scan = SpineScan::run(&content, &[], true)
            .map_err(|e| Self::config_error("scanning content directory for spine", e))?;
        let layout = SpineLayout::OnePerVertebra {
            ext: FORMAT.to_string(),
            format: FORMAT.to_string(),
        };
        let spine = VirtualSpine::build(scan, &root, layout)
            .map_err(|e| Self::config_error("building virtual spine", e))?;

        let moulded = spine.mould();
        let rheo_context = spine.vertebra_injections();
        let global_context = spine.global_context(FormatContext {
            target: Some(FORMAT),
            ext: Some(FORMAT),
            reset_footnotes: true,
            title_overrides: &HashMap::new(),
        });

        let world = RheoWorld::new_for_bundle(
            &root,
            moulded.main.clone(),
            WorldSpec {
                source_overlay: Arc::new(moulded.sources),
                rheo_context: Arc::new(rheo_context),
                global_context: Some(global_context),
                format_name: Some(FORMAT.to_string()),
                ..Default::default()
            },
        )
        .map_err(|e| Self::config_error("building rheo world", e))?;

        Ok(Self {
            root,
            world,
            bundle_text: moulded.main,
        })
    }

    fn config_error(context: &str, err: impl std::fmt::Display) -> RheoError {
        RheoError::ProjectConfig {
            message: format!("{context}: {err}"),
        }
    }

    /// The synthesized bundle root: the text rheo compiles to resolve
    /// cross-page labels, served at [`SynthesizedBundle::PATH`].
    pub fn bundle(&self) -> SynthesizedBundle {
        SynthesizedBundle {
            text: self.bundle_text.clone(),
            path: SynthesizedBundle::PATH,
        }
    }

    /// Synthesize `rel_path` (a page's path relative to `content/`, e.g.
    /// `"intro.typ"`) exactly as rheo would compile it, together with the
    /// line delta into the author's own body.
    ///
    /// Errors when the authored body cannot be found in the synthesized text
    /// exactly once — the assumption the whole line-delta shortcut rests on.
    pub fn synthesize(&self, rel_path: &str) -> Result<SynthesizedPage> {
        let bundle_path = format!("content/{rel_path}");
        let vpath = VirtualPath::new(&bundle_path).map_err(|e| {
            Self::config_error(&format!("{bundle_path} is not a valid virtual path"), e)
        })?;
        let id = RootedPath::new(VirtualRoot::Project, vpath).intern();

        let source = World::source(&self.world, id).map_err(|e| {
            Self::config_error(&format!("reading synthesized source for {bundle_path}"), e)
        })?;
        let text = source.text().to_string();

        let author_path = self.root.join("content").join(rel_path);
        let author_text = std::fs::read_to_string(&author_path).map_err(|e| {
            RheoError::io(
                e,
                format!("reading authored file {}", author_path.display()),
            )
        })?;

        let occurrences = text.matches(author_text.as_str()).count();
        if occurrences != 1 {
            return Err(RheoError::InvalidData {
                message: format!(
                    "expected the authored body of {rel_path} to appear exactly once in its \
                     synthesized text, found {occurrences}"
                ),
            });
        }
        let offset = text
            .find(author_text.as_str())
            .expect("just verified the substring occurs exactly once");

        let line_delta = text[..offset].matches('\n').count();
        let body_line_count = author_text.split('\n').count();

        Ok(SynthesizedPage {
            text,
            line_delta,
            body_line_count,
        })
    }
}

/// A page's synthesized Typst text, plus what is needed to translate a
/// position in it back into the author's own buffer.
pub struct SynthesizedPage {
    pub text: String,
    /// Lines of injected text preceding the author's own body.
    line_delta: usize,
    /// Number of lines the author's own body spans.
    body_line_count: usize,
}

impl SynthesizedPage {
    /// Translate a 0-based line number in the author's own buffer to the
    /// matching line in the synthesized text.
    pub fn author_line_to_synth(&self, author_line: usize) -> usize {
        self.line_delta + author_line
    }

    /// Translate a 0-based line number in the synthesized text back to the
    /// author's own buffer. `None` when the line falls in injected text above
    /// or below the body — not a position the author can be shown.
    pub fn synth_line_to_author(&self, synth_line: usize) -> Option<usize> {
        let author_line = synth_line.checked_sub(self.line_delta)?;
        (author_line < self.body_line_count).then_some(author_line)
    }
}

/// The synthesized bundle-root Typst text and the virtual path it is served
/// at. It splices many files, so it has no line mapping back to any one.
pub struct SynthesizedBundle {
    pub text: String,
    /// Virtual path at the project root, for pinning the file as an entrypoint.
    pub path: &'static str,
}

impl SynthesizedBundle {
    /// The synthetic name `RheoWorld::new_for_bundle` gives the bundle main.
    pub const PATH: &'static str = "rheo_spine.typ";
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Builds a minimal on-disk rheo project (just `content/`) and returns
    /// its root, kept alive by the returned `TempDir`.
    fn project(pages: &[(&str, &str)]) -> TempDir {
        let tmp = TempDir::new().unwrap();
        let content = tmp.path().join("content");
        std::fs::create_dir_all(&content).unwrap();
        for (rel_path, body) in pages {
            let path = content.join(rel_path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap();
            }
            std::fs::write(path, body).unwrap();
        }
        tmp
    }

    #[test]
    fn synthesized_text_carries_rheo_context() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo.synthesize("intro.typ").unwrap();
        assert!(page.text.contains("rheo-context"));
    }

    #[test]
    fn line_delta_is_positive() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo.synthesize("intro.typ").unwrap();
        assert!(page.line_delta > 0);
    }

    #[test]
    fn author_line_round_trips_through_synth_line() {
        let tmp = project(&[("intro.typ", "= Intro\n\nSome body text.\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo.synthesize("intro.typ").unwrap();

        for author_line in 0..page.body_line_count {
            let synth_line = page.author_line_to_synth(author_line);
            assert_eq!(page.synth_line_to_author(synth_line), Some(author_line));
        }
    }

    #[test]
    fn synth_line_above_body_has_no_author_line() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo.synthesize("intro.typ").unwrap();

        assert_eq!(page.synth_line_to_author(0), None);
        assert!(
            page.line_delta > 0,
            "need at least one injected line to test against"
        );
    }

    #[test]
    fn bundle_text_differs_from_page_text() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let bundle = rheo.bundle();
        assert!(!bundle.text.is_empty());
        assert_ne!(bundle.text, rheo.synthesize("intro.typ").unwrap().text);
    }

    #[test]
    fn bundle_path_is_rheo_spine() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        assert_eq!(rheo.bundle().path, "rheo_spine.typ");
    }
}
