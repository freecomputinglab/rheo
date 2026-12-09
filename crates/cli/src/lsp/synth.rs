//! Turning an author's buffer into the Typst text rheo would compile for a
//! language server, plus the line delta to undo it.
//!
//! rheo prepends a whole-line-terminated prefix (a `target()` polyfill, the
//! `rheo-context()` binding, index helpers, and the project's `[spine]
//! prelude`) to every vertebra's own source, and appends a metadata beacon
//! after it. Because every prepended segment ends at a line boundary, the
//! author's own text keeps its columns exactly and is displaced by a whole
//! number of lines: that number is the "line delta" [`SynthesizedPage`]
//! carries.
//!
//! The text comes from rheo-core's [`LspSession`], which writes rheo's
//! context into the source as literals (tinymist cannot supply `sys.inputs`)
//! and imports rheo's templates from support files [`RheoProject`] keeps on
//! disk in the project while it is open.

use rheo_core::project::ProjectConfig;
use rheo_core::{
    Buffers, Build, BuildOptions, FormatPlugin, LspPage, LspSession, Result, RheoError,
};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tracing::{debug, warn};

/// The output format this module synthesizes pages for. An LSP always wants
/// rheo's HTML view of a project, so this is the only target built today.
const FORMAT: &str = "html";

/// One loaded rheo project, ready to synthesize any vertebra's Typst text from
/// either the file on disk or an editor buffer. rheo's support files are
/// written into the project on [`Self::open`] and removed on drop.
pub struct RheoProject {
    root: PathBuf,
    /// The content directory relative to `root`, `/`-separated; empty when
    /// content sits at the root.
    content_dir: String,
    /// The `[spine] prelude` path, relative to the content directory.
    prelude: Option<String>,
    session: LspSession,
    /// The session prepared with the prelude buffer last synthesized from, by
    /// its text: a session reads the prelude once, when it is prepared.
    buffered: Mutex<Option<(String, Arc<LspSession>)>>,
    /// Every support file written under `root`, removed on drop.
    written: Vec<PathBuf>,
}

impl RheoProject {
    /// Load the project rooted at `root` as `rheo.toml` describes it, prepare
    /// an HTML-only build that writes nothing, and write its support files.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let project = ProjectConfig::from_path(root.as_ref(), None)?;
        let root = project.root.clone();
        let content_dir = project
            .config
            .resolve_content_dir(&root)
            .and_then(|dir| dir.strip_prefix(&root).ok().map(Path::to_path_buf))
            .map(|dir| dir.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        let prelude = rheo_core::Spine::merged_over(
            project.config.spine_for_plugin(FORMAT),
            project.config.spine.as_ref(),
        )
        .prelude;
        let plugins: Vec<Box<dyn FormatPlugin>> = vec![Box::new(rheo_html::HtmlPlugin)];
        let opts = BuildOptions {
            formats: vec![FORMAT.to_string()],
            ..Default::default()
        };
        let build = Arc::new(Build::prepare(project, plugins, opts)?);
        let session = build.lsp_session(FORMAT, &Buffers::default())?;

        let mut project = Self {
            root,
            content_dir,
            prelude,
            session,
            buffered: Mutex::new(None),
            written: Vec::new(),
        };
        project.write_support_files()?;
        Ok(project)
    }

    /// Writes the support files the session imports, leaving a file whose text
    /// is already there untouched: a language server watching it would
    /// otherwise see a change on every reload.
    fn write_support_files(&mut self) -> Result<()> {
        self.written.clear();
        for (rel_path, text) in self.session.support_files()? {
            let path = self.root.join(&rel_path);
            let ctx = |err| RheoError::io(err, format!("writing {}", path.display()));
            self.written.push(path.clone());
            if std::fs::read_to_string(&path).is_ok_and(|have| have == text) {
                continue;
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(ctx)?;
            }
            std::fs::write(&path, &text).map_err(ctx)?;
            debug!(path = %path.display(), "wrote language-server support file");
        }
        Ok(())
    }

    /// Replaces this project with a freshly opened one at the same root. If it
    /// cannot be opened this project is kept and its support files restored,
    /// since the failed attempt's own drop removes what it wrote.
    pub fn reloaded(&mut self) -> Result<Self> {
        match Self::open(&self.root) {
            Ok(new) => {
                // Both own the same paths; this one must not remove them.
                self.written.retain(|path| !new.written.contains(path));
                Ok(new)
            }
            Err(err) => {
                if let Err(restore) = self.write_support_files() {
                    warn!(%restore, "could not restore language-server support files");
                }
                Err(err)
            }
        }
    }

    /// The build this project synthesizes from, for sharing with other checks.
    pub fn build(&self) -> &Arc<Build> {
        self.session.build()
    }

    /// Whether the spine holds `rel_path`, a page relative to the content
    /// directory.
    pub fn has_page(&self, rel_path: &str) -> bool {
        let path = self.project_path(rel_path);
        self.session.pages().any(|page| page == path)
    }

    /// The project root.
    pub fn root(&self) -> PathBuf {
        self.root.clone()
    }

    /// The absolute content directory, against which page paths are relative.
    pub fn content_dir(&self) -> PathBuf {
        self.root.join(&self.content_dir)
    }

    /// The absolute path of `rel_path`, a page relative to the content
    /// directory. Pages `auto_index` synthesizes have nothing on disk there.
    pub fn page_path(&self, rel_path: &str) -> PathBuf {
        self.root.join(self.project_path(rel_path))
    }

    /// `rel_path`'s synthesized text, with `buffer` as its body when given and
    /// else whatever a build would read for it (the file, or the page
    /// `auto_index` synthesizes).
    pub fn synthesize_text(&self, rel_path: &str, buffer: Option<&str>) -> Result<String> {
        let path = self.project_path(rel_path);
        Ok(self
            .session
            .page(&path, &self.buffers(rel_path, buffer))?
            .text)
    }

    /// `path` as `buffers` has it, through a session that read `prelude`, the
    /// editor's text of the prelude file, when that is given.
    fn page(&self, path: &str, buffers: &Buffers, prelude: Option<&str>) -> Result<LspPage> {
        let Some(text) = prelude.filter(|_| self.prelude.is_some()) else {
            return self.session.page(path, buffers);
        };
        let mut cached = self.buffered.lock().unwrap_or_else(|e| e.into_inner());
        let session = match cached.as_ref().filter(|(have, _)| have == text) {
            Some((_, session)) => session.clone(),
            None => {
                let session = Arc::new(self.build().lsp_session(FORMAT, buffers)?);
                *cached = Some((text.to_string(), session.clone()));
                session
            }
        };
        session.page(path, buffers)
    }

    /// `buffer`, when given, as the text of `rel_path`.
    fn buffers(&self, rel_path: &str, buffer: Option<&str>) -> Buffers {
        self.buffers_with(rel_path, buffer, None)
    }

    /// `buffer` as the text of `rel_path` and `prelude` as the text of the
    /// `[spine] prelude` file, each when given.
    fn buffers_with(&self, rel_path: &str, buffer: Option<&str>, prelude: Option<&str>) -> Buffers {
        let prelude = self.prelude.as_deref().zip(prelude);
        buffer
            .map(|text| (rel_path, text))
            .into_iter()
            .chain(prelude)
            .map(|(rel, text)| (self.page_path(rel), text.to_string()))
            .collect()
    }

    /// `rel_path` (relative to the content directory) as a project-relative
    /// path, the way the session names its files.
    fn project_path(&self, rel_path: &str) -> String {
        if self.content_dir.is_empty() {
            rel_path.to_string()
        } else {
            format!("{}/{rel_path}", self.content_dir)
        }
    }

    /// Synthesize `rel_path` (a page's path relative to the content
    /// directory, e.g. `"intro.typ"`) from the file on disk. See
    /// [`Self::synthesize_buffer`].
    pub fn synthesize(&self, rel_path: &str) -> Result<SynthesizedPage> {
        let author_path = self.page_path(rel_path);
        let author_text = std::fs::read_to_string(&author_path).map_err(|e| {
            RheoError::io(
                e,
                format!("reading authored file {}", author_path.display()),
            )
        })?;
        self.synthesize_buffer(rel_path, &author_text)
    }

    /// Synthesize `rel_path` as a language server hands it to tinymist, with
    /// `author_text` (the editor's live buffer) as the page's own body,
    /// together with the line delta into that body.
    ///
    /// The injection stays the one derived from the spine at [`Self::open`];
    /// only the body spliced in changes.
    pub fn synthesize_buffer(&self, rel_path: &str, author_text: &str) -> Result<SynthesizedPage> {
        self.synthesize_page(rel_path, author_text, None)
    }

    /// As [`Self::synthesize_buffer`], with `prelude` (the editor's buffer of
    /// the `[spine] prelude` file, when open) spliced in place of the file.
    pub fn synthesize_page(
        &self,
        rel_path: &str,
        author_text: &str,
        prelude: Option<&str>,
    ) -> Result<SynthesizedPage> {
        let path = self.project_path(rel_path);
        let buffers = self.buffers_with(rel_path, Some(author_text), prelude);
        let page = self.page(&path, &buffers, prelude)?;
        let line_delta = page
            .line_delta(&path)
            .ok_or_else(|| RheoError::InvalidData {
                message: format!("the synthesized text of {path} does not carry its authored body"),
            })?;
        let prelude = self.prelude.as_deref().and_then(|rel| {
            let text = match prelude {
                Some(text) => text.to_string(),
                None => std::fs::read_to_string(self.page_path(rel)).ok()?,
            };
            Some(Span {
                path: self.page_path(rel),
                start: page.line_delta(&self.project_path(rel))?,
                lines: text.split('\n').count(),
            })
        });
        Ok(SynthesizedPage {
            text: page.text,
            line_delta,
            body_line_count: author_text.split('\n').count(),
            prelude,
        })
    }

    /// The path of the `[spine] prelude` file relative to the content
    /// directory, when one is set.
    pub fn prelude_rel(&self) -> Option<&str> {
        self.prelude.as_deref()
    }

    /// The prelude file's `text` as a language server sees it: the first
    /// page's synthesis with an empty body, so the prelude is read with
    /// rheo's context in scope. Its own lines are the page's "body".
    pub fn synthesize_prelude(&self, text: &str) -> Result<SynthesizedPage> {
        let rel = self
            .prelude
            .as_deref()
            .ok_or_else(|| RheoError::InvalidData {
                message: "the project sets no spine prelude".into(),
            })?;
        let host = self
            .session
            .pages()
            .next()
            .ok_or_else(|| RheoError::InvalidData {
                message: "the project has no page to host its prelude".into(),
            })?;
        let host = host
            .strip_prefix(&format!("{}/", self.content_dir))
            .unwrap_or(host);
        let buffers = self.buffers_with(host, Some(""), Some(text));
        let page = self.page(&self.project_path(host), &buffers, Some(text))?;
        let line_delta =
            page.line_delta(&self.project_path(rel))
                .ok_or_else(|| RheoError::InvalidData {
                    message: format!("the synthesized text of {host} does not carry the prelude"),
                })?;
        Ok(SynthesizedPage {
            text: page.text,
            line_delta,
            body_line_count: text.split('\n').count(),
            prelude: None,
        })
    }
}

impl Drop for RheoProject {
    fn drop(&mut self) {
        for path in &self.written {
            if let Err(err) = std::fs::remove_file(path) {
                warn!(path = %path.display(), %err, "could not remove language-server support file");
            }
        }
        // Each written file's now-empty ancestors below the root; a directory
        // still holding anything (the author's own files) refuses removal.
        for path in &self.written {
            for dir in path.ancestors().skip(1) {
                if dir == self.root || std::fs::remove_dir(dir).is_err() {
                    break;
                }
            }
        }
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
    /// Where the `[spine] prelude` file sits in `text`, when it is not the
    /// document this page was synthesized for.
    prelude: Option<Span>,
}

/// A run of lines of a synthesized page that one authored file supplied.
#[derive(Clone, Debug)]
pub struct Span {
    /// The authored file's absolute path.
    pub path: PathBuf,
    /// First line of the file in the synthesized text.
    pub start: usize,
    pub lines: usize,
}

impl Span {
    /// The file's own line for synthesized line `synth_line`, when inside it.
    pub fn line_of(&self, synth_line: usize) -> Option<usize> {
        let line = synth_line.checked_sub(self.start)?;
        (line < self.lines).then_some(line)
    }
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

    /// The prelude file's span in this page, when it is another document's.
    pub fn prelude(&self) -> Option<&Span> {
        self.prelude.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    /// Builds a minimal on-disk rheo project with `rheo_toml` (after its
    /// `version`) and `pages` under `content_dir`, kept alive by the returned
    /// `TempDir`.
    fn project_with(rheo_toml: &str, content_dir: &str, pages: &[(&str, &str)]) -> TempDir {
        let tmp = TempDir::new().unwrap();
        let toml = format!("version = \"{}\"\n{rheo_toml}", env!("CARGO_PKG_VERSION"));
        std::fs::write(tmp.path().join("rheo.toml"), toml).unwrap();
        let content = tmp.path().join(content_dir);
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

    fn project(pages: &[(&str, &str)]) -> TempDir {
        project_with("content_dir = \"content\"\n", "content", pages)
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
    fn honours_content_dir_and_exclude() {
        let tmp = project_with(
            "content_dir = \"src\"\n[spine]\nexclude = [\"drafts/**\"]\n",
            "src",
            &[("intro.typ", "= Intro\n"), ("drafts/wip.typ", "= Draft\n")],
        );
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo.synthesize("intro.typ").unwrap();
        assert!(page.text.contains("= Intro"));
        assert!(!page.text.contains("sys.inputs.at(\"rheo-context\""));
        assert_eq!(page.text.lines().nth(page.line_delta), Some("= Intro"));
    }

    #[test]
    fn support_files_live_only_while_open() {
        let tmp = project(&[("intro.typ", "= Intro\n")]);
        let files = [".rheo/lsp/typ/metadata.typ", ".rheo/lsp/typ/rheo.typ"];
        let rheo = RheoProject::open(tmp.path()).unwrap();
        for file in files {
            assert!(tmp.path().join(file).is_file(), "{file} missing while open");
        }
        drop(rheo);
        for file in files {
            assert!(
                !tmp.path().join(file).exists(),
                "{file} outlived the project"
            );
        }
        assert!(!tmp.path().join(".rheo").exists());
        assert!(tmp.path().join("content/intro.typ").is_file());
    }

    #[test]
    fn synthesizes_each_spine_page_and_substitutes_a_buffer() {
        let tmp = project_with(
            "content_dir = \"src\"\n",
            "src",
            &[("a.typ", "= A\n"), ("ch/b.typ", "= B\n")],
        );
        let rheo = RheoProject::open(tmp.path()).unwrap();
        for page in ["a.typ", "ch/b.typ"] {
            let text = rheo.synthesize_text(page, None).unwrap();
            assert!(text.contains("rheo-context"), "{page}");
        }
        let edited = rheo.synthesize_text("a.typ", Some("= Edited\n")).unwrap();
        assert!(edited.contains("= Edited") && !edited.contains("= A\n"));
    }

    #[test]
    fn buffer_text_replaces_disk_text() {
        let tmp = project(&[("intro.typ", "= On disk\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let page = rheo
            .synthesize_buffer("intro.typ", "= In the buffer\n")
            .unwrap();
        assert!(page.text.contains("= In the buffer"));
        assert!(!page.text.contains("= On disk"));
    }

    #[test]
    fn body_edit_does_not_move_injection() {
        let tmp = project(&[("intro.typ", "= On disk\n")]);
        let rheo = RheoProject::open(tmp.path()).unwrap();
        let disk = rheo.synthesize("intro.typ").unwrap();
        let buffer = rheo
            .synthesize_buffer("intro.typ", "= Edited heading\n\nMore.\n")
            .unwrap();
        assert_eq!(disk.line_delta, buffer.line_delta);
        assert_eq!(buffer.body_line_count, 4);
    }
}
