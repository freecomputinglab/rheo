mod scan;
mod section;
mod serialize;
mod tree;

pub use serialize::FormatContext;
use tree::{SpineNode, tree_indices};

use crate::buffers::Buffers;
use crate::parser;
use crate::reticulate::bundle_source::{BundleSource, MarrowSource};
use crate::reticulate::document_meta::DocumentTitle;
use crate::reticulate::handle::Handle;
use crate::synth::typst_source::{TypstBlock, TypstStmt};
use crate::util::path::to_forward_slash;
use crate::{
    MARROW_FILE, MARROW_RESERVED_FILES, RESERVED_LIGAMENT_LABEL_PREFIX, RESERVED_META_LABEL_PREFIX,
    Result, RheoError,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tracing::warn;

// ── Directory scan: SpineScan ────────────────────────────────────────────────

/// A content directory scanned into a structured spine tree.
///
/// Built via [`SpineScan::run`], which walks the directory on disk.
#[derive(Debug)]
pub struct SpineScan {
    /// Ordered flat file list in pre-order (feeds `VirtualSpine::build` later).
    pub files: Vec<PathBuf>,
    /// Structured tree; `node.vertebra()` indexes into `files` (== pre-order position).
    pub tree: Vec<SpineNode>,
    /// Indices into `files` of a landing page synthesized by `auto_index`
    /// rather than found on disk — the notional `<dir>/index.typ` path a
    /// directory with children and no landing file gets instead of a
    /// non-clickable group. `VirtualSpine::build` reads this to know which
    /// files to synthesize a source for rather than read from disk.
    pub synthesized: HashSet<usize>,
}

impl SpineScan {
    /// Recursively scan `content_dir`, producing the structured spine tree and
    /// its matching ordered flat file list.
    ///
    /// `exclude` is a list of glob patterns matched against each candidate
    /// path relative to `content_dir` (forward-slash separated); matching
    /// files or directories are dropped entirely. `auto_index` is `[spine]
    /// auto_index` — whether a directory with children and no landing file
    /// gets a synthesized one instead of becoming a non-clickable group.
    pub fn run(content_dir: &Path, exclude: &[String], auto_index: bool) -> Result<SpineScan> {
        Self::run_with_marrow(content_dir, exclude, MARROW_FILE, auto_index, None)
    }

    /// As [`Self::run`], but with the project's configured marrow filename —
    /// that file is inlined at bundle root rather than compiled as a vertebra,
    /// so the scan must skip it whatever it is called. `prelude` is the
    /// `[spine] prelude` path (already relative to `content_dir`, like
    /// `exclude`) — it is spliced into every vertebra's own source rather than
    /// compiled as one of its own, so the scan must skip it too.
    pub fn run_with_marrow(
        content_dir: &Path,
        exclude: &[String],
        marrow_file: &str,
        auto_index: bool,
        prelude: Option<&str>,
    ) -> Result<SpineScan> {
        // The marrow file is inlined at bundle root, never compiled as a
        // vertebra, so the scan must not see it. Injected as an escaped literal
        // pattern rather than read from the user's `exclude`, which stays their
        // own knob; `literal_separator` keeps it matching only at the top level,
        // where marrow is actually read from.
        let mut exclude_patterns = exclude.to_vec();
        let marrow_names: Vec<&str> = std::iter::once(marrow_file)
            .chain(MARROW_RESERVED_FILES)
            .collect();
        exclude_patterns.extend(marrow_names.iter().map(|n| globset::escape(n)));
        // The prelude is spliced into every vertebra's own source, not
        // compiled as a vertebra of its own — same reasoning as marrow, and
        // escaped for the same reason: it's a literal path the user wrote.
        if let Some(prelude) = prelude {
            exclude_patterns.push(globset::escape(prelude));
        }
        let exclude_set = Self::build_exclude_set(&exclude_patterns)?;

        let mut files = Vec::new();
        let mut synthesized = HashSet::new();
        let tree = Self::scan_dir(
            content_dir,
            content_dir,
            &exclude_set,
            auto_index,
            &mut files,
            &mut synthesized,
        )?;

        if files.is_empty() {
            return Err(RheoError::project_config("need at least one .typ file"));
        }

        // Only the marrow file directly under content_dir is inlined at the
        // bundle root. A same-named file deeper in the tree is compiled as an
        // ordinary vertebra — visible, but almost certainly not what the author
        // meant, and its leading dot is sanitized into a page named _marrow, so
        // say so rather than letting it look like marrow that silently did
        // nothing.
        for file in &files {
            let name = file.file_name().and_then(|n| n.to_str());
            if name.is_some_and(|n| marrow_names.contains(&n)) {
                let shown = file.strip_prefix(content_dir).unwrap_or(file);
                warn!(
                    path = %to_forward_slash(shown),
                    "marrow is only read from the top level of the content directory; \
                     this nested file is being compiled as an ordinary page"
                );
            }
        }

        debug_assert!(
            {
                let indices = tree_indices(&tree);
                let unique: HashSet<usize> = indices.iter().copied().collect();
                indices.len() == unique.len() && indices.iter().all(|&i| i < files.len())
            },
            "spine scan tree indices must be unique and in range"
        );

        Ok(SpineScan {
            files,
            tree,
            synthesized,
        })
    }

    /// Build a flat spine (no nesting) from an explicit, ordered file list.
    ///
    /// Each file becomes a top-level leaf whose segment is its full `:`-joined
    /// disk-path handle relative to `content_dir` (e.g. `a/notes.typ` →
    /// `a:notes`), preserving the given order. Used for single-file projects and
    /// wherever an explicit ordering is supplied rather than a directory scan.
    pub fn flat(files: &[PathBuf], content_dir: &Path) -> SpineScan {
        let tree = files
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let stem =
                    to_forward_slash(&f.strip_prefix(content_dir).unwrap_or(f).with_extension(""));
                let segment = stem
                    .split('/')
                    .map(Handle::sanitize_segment)
                    .collect::<Vec<_>>()
                    .join(":");
                SpineNode::leaf(segment, i)
            })
            .collect();
        SpineScan {
            files: files.to_vec(),
            tree,
            synthesized: HashSet::new(),
        }
    }

    /// The handle each scanned file gets from its position in the tree: the
    /// `:`-joined path of ancestor segments down to it, indexed like
    /// [`SpineScan::files`]. Group nodes (a directory with no landing page, a
    /// `[[spine.section]]`) prefix their descendants without claiming a slot.
    ///
    /// Derivation is format-independent — no output layout, no extension — so a
    /// caller that only wants handles (`rheo migrate` resolving a `.typ` link
    /// target) asks for them without naming a format.
    pub fn handles(&self) -> Vec<Handle> {
        let mut handles: Vec<Handle> = vec![Handle::default(); self.files.len()];
        for node in &self.tree {
            node.visit("", &mut |path, node| {
                if let Some(&i) = node.vertebra()
                    && let Some(slot) = handles.get_mut(i)
                {
                    *slot = Handle::new(path.to_string());
                }
            });
        }
        handles
    }

    /// The same handles, keyed by each file's canonical path — the direction a
    /// caller resolving an on-disk path into a handle needs.
    pub fn handles_by_path(&self) -> HashMap<PathBuf, Handle> {
        self.files
            .iter()
            .zip(self.handles())
            .map(|(file, handle)| {
                let path =
                    crate::util::path::canonicalize_path(file).unwrap_or_else(|_| file.clone());
                (path, handle)
            })
            .collect()
    }
}

// ── Bundle spine: VirtualSpine, Vertebra, SpineLayout ────────────────────────

/// How a spine is compiled into output files under the bundle path.
#[derive(Clone)]
pub enum SpineLayout {
    /// One output file per vertebra (e.g. HTML: "intro.html", "closing.html").
    OnePerVertebra { ext: String, format: String },
    /// All vertebrae in one combined output (e.g. PDF: "doc.pdf").
    SingleCombined { output_name: String, format: String },
}

/// Resolved metadata for one vertebra in a bundle compile.
#[derive(Clone)]
pub struct Vertebra {
    /// Path relative to the project root, forward-slash separated (for `#include`).
    pub rel_path: String,
    /// Output path key in VirtualFs (e.g. "intro.html").
    pub output_path: String,
    /// Primary synthesized cross-vertebra handle label (e.g. "intro" or "chapters:intro").
    pub handle: Handle,
    /// Additional handle aliases; always includes the `<stem.typ>` escape form.
    pub extra_handles: Vec<String>,
    /// Whether the canonical `<handle>` label should be emitted as a bundle anchor.
    /// False when a user-authored label already occupies the canonical name.
    pub emit_handle: bool,
    /// Document title for `#document title:` and `@handle` display text.
    pub title: String,
    /// The vertebra's raw source text, retained for the Mould stage.
    pub source: String,
    /// Whether `source` was synthesized by `auto_index` rather than read from
    /// a real file on disk — there is nothing on disk to fall back to, so the
    /// Mould stage (`crate::reticulate::mould`) must always serve it from the
    /// moulded overlay, with or without rewrites.
    pub synthesized: bool,
}

impl Vertebra {
    /// Return `true` if this vertebra's output path collides with `other`.
    pub fn collides_with(&self, other: &Vertebra) -> bool {
        self.output_path == other.output_path
    }
}

/// The project's `[spine] prelude`: its own text plus the project-relative
/// path it was read from, so a diagnostic landing inside it can be
/// attributed to that file instead of to whichever vertebra it was inlined
/// into.
#[derive(Debug, Clone)]
pub struct SpinePrelude {
    pub path: String,
    pub text: String,
}

/// The Typst source injected around one vertebra's own body: `generated`
/// and, when configured, the project's own `[spine] prelude` prepended
/// before it, an `epilogue` appended after it. See
/// [`VirtualSpine::vertebra_injections`].
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct VertebraInjection {
    /// Typst rheo generates for this vertebra: the `rheo-metadata` helper
    /// and the `rheo-context()` binding.
    pub generated: String,
    /// The project's `[spine] prelude`, inlined verbatim (trimmed, with no
    /// trailing separator), with the project-relative path it came from.
    /// `None` when unset.
    pub project_prelude: Option<(String, Arc<str>)>,
    /// Text appended after the vertebra's own source (the metadata beacon,
    /// when emitted for this layout — empty otherwise).
    pub epilogue: String,
}

/// A resolved spine ready for bundle compilation.
///
/// Constructed via `VirtualSpine::build`; call `source()` to get the synthesized
/// Typst source that drives `RheoWorld::compile_bundle`.
#[derive(Clone)]
pub struct VirtualSpine {
    pub vertebrae: Vec<Vertebra>,
    pub layout: SpineLayout,
    /// Structural overlay over `vertebrae`; a flat one-level tree today, but the
    /// foundation for arbitrary nesting later.
    pub tree: Vec<SpineNode>,
    /// Resolved title for the combined output document, when configured
    /// (per-format `[plugin.spine] title`, else the global `[spine] title`).
    /// Not set by `build()` itself — callers resolve it from config and apply
    /// it with [`Self::with_title`], since `VirtualSpine` is built from a pure
    /// directory scan with no config access of its own.
    pub title: Option<String>,
    /// Marrow emitted at bundle root, outside every document, so it can mint
    /// extra output files. Resolved by callers (the author's `.marrow.typ`,
    /// plus any package-declared contributions) and applied with
    /// [`Self::with_marrow`], for the same no-config-access reason as `title`.
    pub marrow: Vec<MarrowSource>,
    /// Marrow spliced BEFORE every document instead of after, so a `#show`/`#set`
    /// rule in it reaches pre-existing vertebrae (introspection is bundle-wide,
    /// not sequential). Global-by-default and powerful — opt-in only, applied
    /// with [`Self::with_marrow_prologue`].
    pub marrow_prologue: Vec<MarrowSource>,
    /// The project's `[spine] prelude`, prepended inside every vertebra rather
    /// than at bundle root, so its bindings are in the page's own scope.
    /// Resolved by callers and applied with [`Self::with_vertebra_prelude`],
    /// for the same no-config-access reason as `title`.
    pub vertebra_prelude: Option<SpinePrelude>,
}

impl VirtualSpine {
    /// Attach a resolved spine title, builder-style.
    pub fn with_title(mut self, title: Option<String>) -> Self {
        self.title = title;
        self
    }

    /// Attach the project's per-vertebra Typst prelude, builder-style.
    pub fn with_vertebra_prelude(mut self, prelude: Option<SpinePrelude>) -> Self {
        self.vertebra_prelude = prelude;
        self
    }

    /// Attach marrow contributions spliced after every document (today's
    /// default position), builder-style.
    pub fn with_marrow(mut self, marrow: Vec<MarrowSource>) -> Self {
        self.marrow = marrow;
        self
    }

    /// Attach marrow contributions spliced before every document, builder-style.
    pub fn with_marrow_prologue(mut self, marrow: Vec<MarrowSource>) -> Self {
        self.marrow_prologue = marrow;
        self
    }

    /// Pre-order walk of `self.tree`, yielding `&Vertebra` for every node that
    /// points at one, in the same order as `self.vertebrae` for the trivial flat
    /// tree built by `build()`. Group nodes with `vertebra: None` still recurse
    /// into their children. A stale index is silently skipped, never panics.
    pub fn flat_vertebrae(&self) -> Vec<&Vertebra> {
        tree_indices(&self.tree)
            .into_iter()
            .filter_map(|i| self.vertebrae.get(i))
            .collect()
    }

    /// The vertebra a tree node points at, or `None` for a group node or a
    /// stale index. Never panics — looks up via `.get`.
    pub fn vertebra_of(&self, node: &SpineNode) -> Option<&Vertebra> {
        node.vertebra().and_then(|&i| self.vertebrae.get(i))
    }

    /// Resolve a list of spine files into a `VirtualSpine` with computed handles,
    /// output paths, and titles.
    ///
    /// `content_dir` is the project content root; stems are computed relative to it
    /// so `content/chapters/intro.typ` yields handle `intro` (or `chapters:intro`
    /// on a cross-directory stem collision). Pass `project_root` for `#include` paths.
    pub fn build(scan: SpineScan, project_root: &Path, layout: SpineLayout) -> Result<Self> {
        Self::build_with(scan, project_root, layout, &Buffers::default())
    }

    /// [`Self::build`], reading each spine file from `buffers` before disk.
    pub fn build_with(
        scan: SpineScan,
        project_root: &Path,
        layout: SpineLayout,
        buffers: &Buffers,
    ) -> Result<Self> {
        let handles = scan.handles();
        let SpineScan {
            files,
            tree,
            synthesized,
        } = scan;

        // First pass: parse each file, compute handles, collect user labels.
        struct FileInfo {
            file: PathBuf,
            handle: Handle,
            escape: String,
            output_path: String,
            rel_path: String,
            title: String,
            source: String,
            synthesized: bool,
        }

        // Union of all user-authored labels across the spine, as they land in
        // the bundle. Used by the page-handle checks below (canonical-skip and
        // escape-collision) to detect a user label occupying a synthesized
        // handle name.
        let mut user_labels: HashSet<String> = HashSet::new();

        let file_infos: Result<Vec<FileInfo>> = files
            .iter()
            .enumerate()
            .zip(handles.iter())
            .map(|((i, file), handle)| {
                let handle = handle.clone();
                let escape = handle.escape();

                let output_path = match &layout {
                    SpineLayout::OnePerVertebra { ext, .. } => handle.output_path(ext),
                    SpineLayout::SingleCombined { output_name, .. } => output_name.clone(),
                };

                // The scan already proved this path exists on disk, or is one
                // of the scan's synthesized indexes — its whole body is a call
                // to the default (overridable) directory-index renderer.
                let is_synthesized = synthesized.contains(&i);
                let source = if is_synthesized {
                    "#rheo-index()\n".to_string()
                } else {
                    buffers.read_to_string(file).map_err(|e| {
                        RheoError::io(e, format!("reading spine file '{}'", file.display()))
                    })?
                };
                let stem = file
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();
                let rel_path = to_forward_slash(file.strip_prefix(project_root).unwrap_or(file));

                // Through the content-addressed cache: a `watch` rebuild
                // re-harvests every vertebra in the spine, and only the
                // edited one's bytes differ.
                let sites = parser::cache::extracted(&source).labels;

                // Title is purely path-derived (filename, title-cased). The
                // real authored title (e.g. via `#set document(title: ...)`,
                // including through an imported `#show:` template) is resolved
                // by Typst itself and read post-compile from `DocumentInfo`
                // (see `crate::plugins::document_meta::DocumentMeta` and
                // `crate::build::flatten_bundle_outputs`); this path-derived
                // value is only a pre-compile placeholder (spine ordering,
                // `@handle` display text before the bundle compiles, etc.).
                // For a synthesized index there is no file an author could
                // publish a beacon from, so this path-derived title is final —
                // it names the directory it stands for, not "Index".
                let title = if is_synthesized {
                    file.parent()
                        .and_then(|p| p.file_name())
                        .map(|name| SpineScan::prettify(&name.to_string_lossy()))
                        .unwrap_or_else(|| DocumentTitle::to_readable_name(&stem))
                } else {
                    DocumentTitle::to_readable_name(&stem)
                };

                // The `rheo-meta:` and `rheo-ligament:` namespaces are
                // reserved for, respectively, the synthesized per-vertebra
                // metadata beacon (`TypstStmt::MetadataBeacon`) and the
                // ligaments protocol (`rheo-ligament-attach`/
                // `rheo-ligament-bind` in `crates/core/src/typ/rheo.typ`,
                // harvested by `crate::build::Build`). Unlike the
                // escape-collision check below (which only fires on an actual
                // collision), any authored label squatting on either prefix
                // is always a hard error — there is no useful silent
                // fallback, and it doesn't matter whether the label happens
                // to match something real in this project.
                for reserved in [RESERVED_META_LABEL_PREFIX, RESERVED_LIGAMENT_LABEL_PREFIX] {
                    if let Some(offending) = sites
                        .definitions
                        .iter()
                        .find(|d| d.name.starts_with(reserved))
                    {
                        return Err(RheoError::invalid_data(format!(
                            "{}: label <{}> uses the reserved `{}` prefix, which rheo uses internally",
                            file.display(),
                            offending.name,
                            reserved
                        )));
                    }
                }

                user_labels.extend(sites.definitions.iter().map(|d| d.name.clone()));

                Ok(FileInfo {
                    file: file.clone(),
                    handle,
                    escape,
                    output_path,
                    rel_path,
                    title,
                    source,
                    synthesized: is_synthesized,
                })
            })
            .collect();
        let file_infos = file_infos?;
        let all_user_labels = user_labels;

        // Second pass: assign emit_handle and check escape uniqueness.
        let mut seen_canonicals: HashSet<Handle> = HashSet::new();
        let mut seen_escapes: HashSet<String> = HashSet::new();

        let vertebrae: Result<Vec<Vertebra>> = file_infos
            .into_iter()
            .map(|fi| {
                // Canonical: skip if claimed by user or already emitted.
                let emit_handle = !all_user_labels.contains(fi.handle.as_str())
                    && !seen_canonicals.contains(&fi.handle);
                seen_canonicals.insert(fi.handle.clone());

                // Escape: must be unique — error on collision.
                if all_user_labels.contains(&fi.escape) || seen_escapes.contains(&fi.escape) {
                    return Err(RheoError::invalid_data(format!(
                        "{}: escape label <{}> collides with another label in the project",
                        fi.file.display(),
                        fi.escape
                    )));
                }
                seen_escapes.insert(fi.escape.clone());

                Ok(Vertebra {
                    rel_path: fi.rel_path,
                    output_path: fi.output_path,
                    handle: fi.handle,
                    extra_handles: vec![fi.escape],
                    emit_handle,
                    title: fi.title,
                    source: fi.source,
                    synthesized: fi.synthesized,
                })
            })
            .collect();

        let vertebrae = vertebrae?;

        debug_assert!(
            {
                let indices = tree_indices(&tree);
                let unique: HashSet<usize> = indices.iter().copied().collect();
                indices.len() == vertebrae.len() && unique.len() == indices.len()
            },
            "spine tree must reference every vertebra exactly once"
        );

        Ok(Self {
            vertebrae,
            layout,
            tree,
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        })
    }

    /// Per-vertebra Typst injections, keyed by include path (`rel_path`): a
    /// `prelude` (prepended before the vertebra's own body) and an `epilogue`
    /// (appended after it).
    ///
    /// Each vertebra's `prelude` defines `rheo-metadata` (see
    /// [`TypstStmt::MetadataHelper`]) followed by the `rheo-context()`
    /// function, which composes this file's own `handle` and `metadata-of:
    /// rheo-metadata` with the format-global values (`spine`, `spine-flat`,
    /// `target`, `ext`) spread from `sys.inputs.rheo-context`. Only the
    /// per-file `handle` is baked here; the shared (potentially large) spine
    /// lives once in [`Self::global_context`], not duplicated per vertebra.
    /// `sys.inputs` reads need no `#context`, so authors read `rheo-context()`
    /// fields directly.
    ///
    /// Each vertebra's `epilogue` is its metadata beacon (see
    /// [`TypstStmt::MetadataBeacon`]) — but only for `OnePerVertebra` layouts.
    /// A `SingleCombined` (PDF) layout wraps every vertebra in one shared
    /// `#document(...)`, where a beacon would leak the preceding vertebra's
    /// `set document(...)` state into the next one (confirmed empirically in
    /// `docs/spikes/typst-native-metadata.md`, Q6), so `epilogue` is empty
    /// there; `rheo-metadata` is still defined (it just finds no beacon and
    /// returns `(:)`).
    ///
    /// `rheo-index-at` (see [`TypstStmt::IndexHelper`]) — the default,
    /// overridable renderer a synthesized directory-index vertebra's body
    /// calls — is imported next, then bound to this vertebra's own handle as
    /// `rheo-index()` (see [`TypstStmt::IndexBinding`]).
    ///
    /// `self.vertebra_prelude` goes last, so it can call the `rheo-context()`
    /// defined above it, and so a `#let rheo-index() = ...` in it shadows the
    /// default. Keying by vertebra is also what keeps it out of the
    /// library file it imports, which would otherwise recurse.
    pub fn vertebra_injections(&self) -> HashMap<String, VertebraInjection> {
        let emit_beacon = matches!(self.layout, SpineLayout::OnePerVertebra { .. });
        // Trimmed once and shared (via `Arc<str>`) across every vertebra,
        // rather than reallocated per vertebra for the same text.
        let project_prelude: Option<(String, Arc<str>)> = self
            .vertebra_prelude
            .as_ref()
            .map(|p| (p.path.clone(), Arc::from(p.text.trim_end())));
        self.vertebrae
            .iter()
            .map(|v| {
                let generated = TypstBlock(vec![
                    TypstStmt::MetadataHelper,
                    TypstStmt::ContextBinding {
                        handle: v.handle.clone(),
                    },
                    TypstStmt::IndexHelper,
                    TypstStmt::IndexBinding,
                ])
                .to_string();
                let epilogue = if emit_beacon {
                    let beacon = TypstStmt::MetadataBeacon {
                        handle: v.handle.clone(),
                    };
                    format!("\n{beacon}\n")
                } else {
                    String::new()
                };
                (
                    v.rel_path.clone(),
                    VertebraInjection {
                        generated,
                        project_prelude: project_prelude.clone(),
                        epilogue,
                    },
                )
            })
            .collect()
    }

    /// Validate that no two vertebrae produce the same output path.
    ///
    /// Skipped for `SingleCombined` layouts where all vertebrae intentionally share
    /// the same output path (e.g. every vertebra produces "book.pdf").
    pub fn check_output_collisions(&self) -> Result<()> {
        if !matches!(self.layout, SpineLayout::OnePerVertebra { .. }) {
            return Ok(());
        }
        let mut seen: HashMap<&str, &Vertebra> = HashMap::new();
        for v in &self.vertebrae {
            if let Some(prev) = seen.insert(v.output_path.as_str(), v) {
                return Err(RheoError::project_config(format!(
                    "spine output path collision: '{}' produced by both '{}' and '{}'",
                    v.output_path, prev.rel_path, v.rel_path
                )));
            }
        }
        Ok(())
    }

    /// Synthesize the virtual main Typst source that drives `RheoWorld::compile_bundle`.
    ///
    /// For `OnePerVertebra` each vertebra becomes a `#document(output-path)[...]` containing
    /// a labeled `#figure` handle anchor followed by a real `#include`.
    /// For `SingleCombined` all vertebrae are wrapped in one `#document`, each with its
    /// own handle anchors emitted immediately before its `#include` so cross-references
    /// resolve to the correct location within the combined output.
    ///
    /// The handle anchor uses `#figure` rather than `#metadata` or a bare label.
    /// `#metadata(none) <label>` fails at compile time ("cannot reference metadata");
    /// `<label>` after a `#document` block labels the document element itself, which
    /// Typst also refuses to reference ("cannot reference document"). A labeled
    /// `#figure([title], kind: "rheo-handle", …)` is the only mechanism that allows
    /// cross-document `@handle` resolution. The corresponding `#show figure.where(kind:
    /// "rheo-handle"): none` in rheo.typ suppresses its rendering.
    pub fn source(&self) -> String {
        self.bundle_source().to_string()
    }

    /// Build the structured `BundleSource` representation of this spine.
    pub fn bundle_source(&self) -> BundleSource {
        self.bundle_source_filtered(None)
    }

    /// Build the structured `BundleSource` for only `subset` of vertebrae —
    /// marrow is still spliced in full regardless (see
    /// [`crate::reticulate::mould::VirtualSpine::mould_subset`]).
    pub fn bundle_source_subset(&self, subset: &std::collections::HashSet<Handle>) -> BundleSource {
        self.bundle_source_filtered(Some(subset))
    }

    fn bundle_source_filtered(
        &self,
        subset: Option<&std::collections::HashSet<Handle>>,
    ) -> BundleSource {
        use crate::reticulate::bundle_source::{BundleAnchor, BundleDocument, BundleSegment};

        let included = |v: &Vertebra| subset.is_none_or(|s| s.contains(&v.handle));

        // A vertebra's handle anchors: the canonical `<handle>` (when emitted) plus
        // the `<handle.typ>` escape aliases. Emitted before the vertebra's include so
        // cross-references resolve to the right location in the output.
        let segment_for = |v: &Vertebra| BundleSegment {
            anchors: v
                .emit_handle
                .then(|| v.handle.as_str())
                .into_iter()
                .chain(v.extra_handles.iter().map(String::as_str))
                .map(|label| BundleAnchor {
                    label: label.to_string(),
                    handle: v.handle.clone(),
                    title: v.title.clone(),
                })
                .collect(),
            include: v.rel_path.clone(),
        };

        let documents = match &self.layout {
            SpineLayout::OnePerVertebra { format, .. } => self
                .vertebrae
                .iter()
                .filter(|v| included(v))
                .map(|v| BundleDocument {
                    output_path: v.output_path.clone(),
                    format: format.clone(),
                    title: v.title.clone(),
                    handle: v.handle.clone(),
                    segments: vec![segment_for(v)],
                })
                .collect(),
            SpineLayout::SingleCombined {
                output_name,
                format,
            } => {
                let title = self
                    .vertebrae
                    .first()
                    .map(|v| v.title.as_str())
                    .unwrap_or("Document")
                    .to_string();
                vec![BundleDocument {
                    output_path: output_name.clone(),
                    format: format.clone(),
                    title,
                    // Combined PDF is one document with no cross-vertebra link
                    // rule; the handle is unused.
                    handle: Handle::default(),
                    segments: self
                        .vertebrae
                        .iter()
                        .filter(|v| included(v))
                        .map(segment_for)
                        .collect(),
                }]
            }
        };

        BundleSource {
            documents,
            marrow_prologue: self.marrow_prologue.clone(),
            marrow: self.marrow.clone(),
        }
    }
}

/// Test fixture shared by the [`scan`] and [`section`] submodules' own test
/// modules (both build spines from an ad hoc directory of empty `.typ`
/// files); private items of this module are visible to all of its
/// descendants, so no re-export is needed for them to reach it.
#[cfg(test)]
fn create_test_dir_with_files(files: &[&str]) -> tempfile::TempDir {
    let temp = tempfile::TempDir::new().unwrap();
    for file in files {
        let path = temp.path().join(file);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&path, "").unwrap();
    }
    temp
}

/// Test fixture shared by [`scan`] and [`section`]: find a direct child node
/// by its `segment`, panicking with the sibling list on a miss.
#[cfg(test)]
fn find_node<'a>(nodes: &'a [SpineNode], segment: &str) -> &'a SpineNode {
    nodes
        .iter()
        .find(|n| n.segment == segment)
        .unwrap_or_else(|| {
            panic!(
                "node '{segment}' not found among {:?}",
                nodes.iter().map(|n| &n.segment).collect::<Vec<_>>()
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn unique_stems_get_bare_handle() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("intro.typ"), "= Intro\n").unwrap();
        fs::write(content.join("closing.typ"), "= Closing\n").unwrap();

        let files = vec![content.join("intro.typ"), content.join("closing.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        assert_eq!(spine.vertebrae[0].handle, "intro");
        assert_eq!(spine.vertebrae[0].extra_handles, vec!["intro.typ"]);
        assert_eq!(spine.vertebrae[0].output_path, "intro.html");
        assert_eq!(spine.vertebrae[1].handle, "closing");
        assert_eq!(spine.vertebrae[1].output_path, "closing.html");
    }

    #[test]
    fn unreadable_vertebra_errors_naming_the_path() {
        // A vertebra that cannot be read must fail the build loudly rather than
        // compile as a blank page.
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        let missing = content.join("gone.typ");

        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let scan = SpineScan::flat(std::slice::from_ref(&missing), &content);
        let err = match VirtualSpine::build(scan, root, layout) {
            Err(e) => e,
            Ok(_) => panic!("an unreadable vertebra must not build"),
        };
        assert!(
            err.to_string().contains("gone.typ"),
            "error must name the unreadable file, got: {err}"
        );
    }

    #[test]
    fn nested_handle_maps_to_slash_output_path() {
        // The handle joins nesting with ':' (a valid Typst label char), but the
        // per-vertebra output_path is a real file path, so nested vertebrae must
        // land in on-disk subdirectories: handle "pages:about" → "pages/about.html".
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(content.join("pages")).unwrap();
        fs::write(content.join("pages").join("about.typ"), "= About\n").unwrap();

        let files = vec![content.join("pages").join("about.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        assert_eq!(spine.vertebrae[0].handle, "pages:about");
        assert_eq!(spine.vertebrae[0].output_path, "pages/about.html");
    }

    #[test]
    fn flat_accessor_matches_vertebrae_order() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("intro.typ"), "= Intro\n").unwrap();
        fs::write(content.join("closing.typ"), "= Closing\n").unwrap();

        let files = vec![content.join("intro.typ"), content.join("closing.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        let expected: Vec<&str> = spine.vertebrae.iter().map(|v| v.handle.as_str()).collect();
        let actual: Vec<&str> = spine
            .flat_vertebrae()
            .iter()
            .map(|v| v.handle.as_str())
            .collect();
        assert_eq!(actual, expected);
    }

    #[test]
    fn vertebra_retains_source() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("intro.typ"), "= Intro <etal>\n\nSee @etal.\n").unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();
        let v = &spine.vertebrae[0];

        // The raw source is retained for the Mould stage.
        assert!(v.source.contains("<etal>"));
    }

    /// A synthesized directory-index vertebra's source is exactly `#rheo-index()`,
    /// and every downstream derivation (handle, output path) comes out
    /// identical to what a real, empty `index.typ` in the same directory
    /// would have produced.
    #[test]
    fn synthesized_index_source_and_output_path_match_a_real_index_typ() {
        let layout = || SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };

        let synthesized_tmp = TempDir::new().unwrap();
        let synthesized_root = synthesized_tmp.path();
        let synthesized_content = synthesized_root.join("content");
        fs::create_dir_all(synthesized_content.join("extras")).unwrap();
        fs::write(
            synthesized_content.join("extras").join("note.typ"),
            "= Note\n",
        )
        .unwrap();
        let scan = SpineScan::run(&synthesized_content, &[], true).unwrap();
        let spine = VirtualSpine::build(scan, synthesized_root, layout()).unwrap();
        let synthesized = spine
            .vertebrae
            .iter()
            .find(|v| v.rel_path.ends_with("extras/index.typ"))
            .expect("extras gets a synthesized index.typ vertebra");
        assert_eq!(synthesized.source, "#rheo-index()\n");

        let real_tmp = TempDir::new().unwrap();
        let real_root = real_tmp.path();
        let real_content = real_root.join("content");
        fs::create_dir_all(real_content.join("extras")).unwrap();
        fs::write(real_content.join("extras").join("index.typ"), "").unwrap();
        fs::write(real_content.join("extras").join("note.typ"), "= Note\n").unwrap();
        let scan = SpineScan::run(&real_content, &[], true).unwrap();
        let spine = VirtualSpine::build(scan, real_root, layout()).unwrap();
        let real = spine
            .vertebrae
            .iter()
            .find(|v| v.rel_path.ends_with("extras/index.typ"))
            .unwrap();

        assert_eq!(synthesized.handle, real.handle);
        assert_eq!(synthesized.output_path, real.output_path);
    }

    /// A synthesized directory-index vertebra is titled after its own
    /// directory, prettified the same way a non-clickable group node would
    /// have been — not "Index".
    #[test]
    fn synthesized_index_titled_after_parent_directory() {
        let layout = || SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(content.join("chapters")).unwrap();
        fs::create_dir_all(content.join("01-intro")).unwrap();
        fs::write(content.join("chapters").join("one.typ"), "= One\n").unwrap();
        fs::write(content.join("01-intro").join("one.typ"), "= One\n").unwrap();

        let scan = SpineScan::run(&content, &[], true).unwrap();
        let spine = VirtualSpine::build(scan, root, layout()).unwrap();

        let chapters = spine
            .vertebrae
            .iter()
            .find(|v| v.rel_path.ends_with("chapters/index.typ"))
            .expect("chapters gets a synthesized index.typ vertebra");
        assert_eq!(chapters.title, "Chapters");

        let intro = spine
            .vertebrae
            .iter()
            .find(|v| v.rel_path.ends_with("01-intro/index.typ"))
            .expect("01-intro gets a synthesized index.typ vertebra");
        assert_eq!(intro.title, "Intro");
    }

    /// A REAL, authored `index.typ` keeps its path-derived "Index" title —
    /// only a synthesized landing page borrows its directory's name.
    #[test]
    fn real_index_typ_keeps_index_title() {
        let layout = || SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(content.join("chapters")).unwrap();
        fs::write(content.join("chapters").join("index.typ"), "").unwrap();
        fs::write(content.join("chapters").join("one.typ"), "= One\n").unwrap();

        let scan = SpineScan::run(&content, &[], true).unwrap();
        let spine = VirtualSpine::build(scan, root, layout()).unwrap();

        let chapters = spine
            .vertebrae
            .iter()
            .find(|v| v.rel_path.ends_with("chapters/index.typ"))
            .unwrap();
        assert_eq!(chapters.title, "Index");
    }

    #[test]
    fn vertebra_injection_prelude_is_composed_function_with_own_handle() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        let chapters = content.join("chapters");
        fs::create_dir_all(&chapters).unwrap();
        fs::write(content.join("intro.typ"), "= Intro\n").unwrap();
        fs::write(chapters.join("intro.typ"), "= Chapter\n").unwrap();

        let files = vec![content.join("intro.typ"), chapters.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        let injections = spine.vertebra_injections();
        // One injection per vertebra, keyed by include path.
        assert_eq!(injections.len(), 2);
        let root_injection = &injections["content/intro.typ"];
        let nested_injection = &injections["content/chapters/intro.typ"];

        // Each bakes only its OWN handle...
        assert!(root_injection.generated.contains("handle: \"intro\""));
        assert!(
            nested_injection
                .generated
                .contains("handle: \"chapters:intro\"")
        );
        for inj in [root_injection, nested_injection] {
            let p = &inj.generated;
            // ...the rheo-metadata helper is defined ahead of rheo-context()...
            assert!(p.contains("#let rheo-metadata(handle) = "));
            assert!(
                p.find("rheo-metadata(handle)").unwrap()
                    < p.find("#let rheo-context() = ").unwrap()
            );
            // ...as a function that spreads the format-global values from
            // sys.inputs (composed, not baked), and carries metadata-of...
            assert!(p.contains("#let rheo-context() = "));
            assert!(p.contains("metadata-of: rheo-metadata"));
            assert!(p.contains("..sys.inputs.rheo-context"));
            // ...and reads the spine off its store, so the large spine is NOT
            // duplicated into the per-file prelude.
            assert!(p.contains("spine-flat: sys.inputs.rheo-spine.get(\"spine-flat\")"));
            assert!(!p.contains("path:"));
            // ...and rheo-index-at (the default, overridable directory-index
            // renderer a synthesized landing page's body calls) is imported
            // after rheo-context(), so a later override can shadow it, and
            // rheo-index() is bound to call it with THIS vertebra's own handle.
            assert!(p.contains("#import \"/typ/rheo.typ\": rheo-index-at"));
            assert!(
                p.find("#let rheo-context() = ").unwrap()
                    < p.find("#import \"/typ/rheo.typ\"").unwrap()
            );
            assert!(p.contains("#let rheo-index() = rheo-index-at(rheo-context().handle)"));
            assert!(
                p.find("#import \"/typ/rheo.typ\"").unwrap()
                    < p.find("#let rheo-index() = rheo-index-at").unwrap()
            );
            // OnePerVertebra layouts get a beacon epilogue naming this vertebra.
            assert!(inj.epilogue.contains("#metadata("));
        }
        assert!(root_injection.epilogue.contains("<rheo-meta:intro>"));
        assert!(
            nested_injection
                .epilogue
                .contains("<rheo-meta:chapters:intro>")
        );

        // Unconfigured `[spine] prelude` appends nothing.
        for inj in [root_injection, nested_injection] {
            assert!(
                inj.generated
                    .ends_with("rheo-index() = rheo-index-at(rheo-context().handle)")
            );
            assert!(inj.project_prelude.is_none());
        }
    }

    #[test]
    fn vertebra_prelude_is_appended_to_every_vertebra_after_the_context_binding() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        let chapters = content.join("chapters");
        fs::create_dir_all(&chapters).unwrap();
        fs::write(content.join("intro.typ"), "= Intro\n").unwrap();
        fs::write(chapters.join("deep.typ"), "= Deep\n").unwrap();

        let files = vec![content.join("intro.typ"), chapters.join("deep.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        // Trailing blank lines are normalized, so a prelude file's own
        // whitespace cannot shift where the vertebra's first line lands.
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout)
            .unwrap()
            .with_vertebra_prelude(Some(SpinePrelude {
                path: "content/_lib/prelude.typ".to_string(),
                text: "#let page-tag = rheo-context().handle\n\n\n".to_string(),
            }));

        let injections = spine.vertebra_injections();
        assert_eq!(injections.len(), 2);

        for key in ["content/intro.typ", "content/chapters/deep.typ"] {
            let inj = &injections[key];
            assert!(
                inj.generated.contains("#let rheo-context() = "),
                "{key}: generated must define the context binding the prelude reads"
            );
            let (path, text) = inj.project_prelude.as_ref().unwrap();
            assert_eq!(path, "content/_lib/prelude.typ");
            // Trailing blank lines are normalized, so a prelude file's own
            // whitespace cannot shift where the vertebra's first line lands.
            assert!(text.ends_with("rheo-context().handle"), "{key}: {text:?}");
        }
    }

    #[test]
    fn vertebra_injection_epilogue_empty_for_single_combined_layout() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("a.typ"), "= A\n").unwrap();

        let files = vec![content.join("a.typ")];
        let layout = SpineLayout::SingleCombined {
            output_name: "book.pdf".into(),
            format: "pdf".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        let injections = spine.vertebra_injections();
        let injection = &injections["content/a.typ"];
        // No beacon under combined PDF (Q6: it would leak into later vertebrae).
        assert_eq!(injection.epilogue, "");
        // The helper (and rheo-context's metadata-of field) are still defined,
        // so `(rheo-context().metadata-of)(...)` is always callable.
        assert!(
            injection
                .generated
                .contains("#let rheo-metadata(handle) = ")
        );
        assert!(injection.generated.contains("metadata-of: rheo-metadata"));
    }

    #[test]
    fn nested_files_get_colon_qualified_handle() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        let a = content.join("a");
        let b = content.join("b");
        fs::create_dir_all(&a).unwrap();
        fs::create_dir_all(&b).unwrap();
        fs::write(a.join("notes.typ"), "").unwrap();
        fs::write(b.join("notes.typ"), "").unwrap();

        let files = vec![a.join("notes.typ"), b.join("notes.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        assert_eq!(spine.vertebrae[0].handle, "a:notes");
        assert_eq!(spine.vertebrae[1].handle, "b:notes");
        assert!(
            spine.vertebrae[0]
                .extra_handles
                .contains(&"a:notes.typ".to_string())
        );
        assert_ne!(
            spine.vertebrae[0].output_path,
            spine.vertebrae[1].output_path
        );
    }

    #[test]
    fn virtual_main_html_shape() {
        let v = Vertebra {
            rel_path: "content/intro.typ".into(),
            output_path: "intro.html".into(),
            handle: "intro".into(),
            extra_handles: vec!["intro.typ".into()],
            emit_handle: true,
            title: "Introduction".into(),
            source: String::new(),
            synthesized: false,
        };
        let spine = VirtualSpine {
            vertebrae: vec![v],
            layout: SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            },
            tree: Vec::new(),
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        };
        let src = spine.source();
        assert!(src.contains("#document(\"intro.html\", format: \"html\""));
        // Per-document init hook: publishes the handle and (per-page) resets footnotes.
        assert!(src.contains("#rheo-page-init(\"intro\")"));
        assert!(src.contains("rheo-handle"));
        assert!(src.contains("[Introduction]"));
        assert!(src.contains("<intro>"));
        assert!(src.contains("<intro.typ>"));
        assert!(src.contains("#include \"content/intro.typ\""));
    }

    #[test]
    fn virtual_main_pdf_shape() {
        let spine = VirtualSpine {
            vertebrae: vec![
                Vertebra {
                    rel_path: "content/a.typ".into(),
                    output_path: "doc.pdf".into(),
                    handle: "a".into(),
                    extra_handles: vec![],
                    emit_handle: true,
                    title: "A".into(),
                    source: String::new(),
                    synthesized: false,
                },
                Vertebra {
                    rel_path: "content/b.typ".into(),
                    output_path: "doc.pdf".into(),
                    handle: "b".into(),
                    extra_handles: vec![],
                    emit_handle: true,
                    title: "B".into(),
                    source: String::new(),
                    synthesized: false,
                },
            ],
            layout: SpineLayout::SingleCombined {
                output_name: "doc.pdf".into(),
                format: "pdf".into(),
            },
            tree: Vec::new(),
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        };
        let src = spine.source();
        assert!(src.contains("#document(\"doc.pdf\", format: \"pdf\""));
        // Combined PDF is one document with an empty handle; the hook still runs
        // (no `ext` at compile time -> the footnote reset inside it is skipped).
        assert!(src.contains("#rheo-page-init(\"\")"));
        assert!(src.contains("#include \"content/a.typ\""));
        assert!(src.contains("#include \"content/b.typ\""));
        // Synthesized handle anchors are now injected into the combined document so
        // cross-vertebra `@handle` references resolve.
        assert!(src.contains("rheo-handle"));
        assert!(src.contains("<a>"));
        assert!(src.contains("<b>"));
    }

    #[test]
    fn single_combined_collision_check_passes() {
        let spine = VirtualSpine {
            vertebrae: vec![
                Vertebra {
                    rel_path: "a.typ".into(),
                    output_path: "book.pdf".into(),
                    handle: "a".into(),
                    extra_handles: vec![],
                    emit_handle: true,
                    title: "A".into(),
                    source: String::new(),
                    synthesized: false,
                },
                Vertebra {
                    rel_path: "b.typ".into(),
                    output_path: "book.pdf".into(),
                    handle: "b".into(),
                    extra_handles: vec![],
                    emit_handle: true,
                    title: "B".into(),
                    source: String::new(),
                    synthesized: false,
                },
            ],
            layout: SpineLayout::SingleCombined {
                output_name: "book.pdf".into(),
                format: "pdf".into(),
            },
            tree: Vec::new(),
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        };
        assert!(spine.check_output_collisions().is_ok());
    }

    #[test]
    fn canonical_skipped_when_user_label_conflicts() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        // Source file hand-authors the same label as rheo would synthesize.
        fs::write(content.join("intro.typ"), "= Intro <intro>\n").unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        // Without prefixing, the raw `<intro>` collides with the canonical handle.
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();

        assert_eq!(spine.vertebrae[0].handle, "intro");
        // Canonical was user-claimed → not emitted.
        assert!(!spine.vertebrae[0].emit_handle);
        // Escape label still present.
        assert!(
            spine.vertebrae[0]
                .extra_handles
                .contains(&"intro.typ".to_string())
        );
    }

    #[test]
    fn escape_label_collision_returns_error() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        // intro.typ hand-authors <intro.typ>, which is the escape alias for intro.typ itself.
        fs::write(content.join("intro.typ"), "= Intro <intro.typ>\n").unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let result = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout);
        match result {
            Err(e) => {
                let msg = e.to_string();
                assert!(msg.contains("intro.typ"), "error should name label: {msg}");
            }
            Ok(_) => panic!("expected escape collision error"),
        }
    }

    #[test]
    fn reserved_meta_label_prefix_returns_error() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        // intro.typ hand-authors a label squatting on the reserved beacon namespace.
        fs::write(content.join("intro.typ"), "#let x = 1 <rheo-meta:intro>\n").unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let result = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout);
        match result {
            Err(e) => {
                let msg = e.to_string();
                assert!(
                    msg.contains("intro.typ") && msg.contains("rheo-meta:intro"),
                    "error should name both file and label: {msg}"
                );
            }
            Ok(_) => panic!("expected reserved meta-label prefix error"),
        }
    }

    #[test]
    fn reserved_ligament_label_prefix_returns_error() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        // intro.typ hand-authors a label squatting on the reserved ligaments namespace.
        fs::write(
            content.join("intro.typ"),
            "#let x = 1 <rheo-ligament:attach>\n",
        )
        .unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let result = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout);
        match result {
            Err(e) => {
                let msg = e.to_string();
                assert!(
                    msg.contains("intro.typ") && msg.contains("rheo-ligament:attach"),
                    "error should name both file and label: {msg}"
                );
            }
            Ok(_) => panic!("expected reserved ligament-label prefix error"),
        }
    }

    #[test]
    fn no_reserved_meta_label_builds_unaffected() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("intro.typ"), "= Intro <intro-section>\n").unwrap();

        let files = vec![content.join("intro.typ")];
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(SpineScan::flat(&files, &content), root, layout).unwrap();
        assert_eq!(spine.vertebrae[0].handle, "intro");
    }

    /// Builds a one-vertebra spine (an `index.typ` under `root/content`),
    /// shared by the prologue/epilogue ordering tests below.
    fn build_single_vertebra_spine(root: &Path) -> VirtualSpine {
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(content.join("index.typ"), "= Index").unwrap();

        let scan = SpineScan::run(&content, &[], true).unwrap();
        VirtualSpine::build(
            scan,
            root,
            SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            },
        )
        .unwrap()
    }

    /// Marrow statements are emitted after every `#document` block by default,
    /// at bundle root, where `document()`/`asset()` are legal — the position a
    /// project gets with no `marrow_prologue` config and a package gets by
    /// shipping `.marrow.typ`.
    #[test]
    fn bundle_source_emits_marrow_after_documents() {
        let tmp = TempDir::new().unwrap();
        let spine = build_single_vertebra_spine(tmp.path()).with_marrow(vec![MarrowSource {
            origin: "content/.marrow.typ".to_string(),
            text: "#asset(\"extra/hello.txt\", \"hi\")".to_string(),
        }]);

        let source = spine.bundle_source().to_string();
        let marrow_at = source
            .find("#asset(\"extra/hello.txt\", \"hi\")")
            .expect("marrow statement emitted");
        let last_document_at = source.rfind("#document(").expect("a document is emitted");
        assert!(
            marrow_at > last_document_at,
            "marrow must follow every document, got:\n{source}"
        );
    }

    /// Prologue marrow — opted into via `with_marrow_prologue` (the project's
    /// `[marrow] position = "prologue"`, or a package's `.marrow.prologue.typ`)
    /// — is emitted before every `#document` block instead.
    #[test]
    fn bundle_source_emits_marrow_prologue_before_documents() {
        let tmp = TempDir::new().unwrap();
        let spine =
            build_single_vertebra_spine(tmp.path()).with_marrow_prologue(vec![MarrowSource {
                origin: "content/.marrow.prologue.typ".to_string(),
                text: "#asset(\"extra/hello.txt\", \"hi\")".to_string(),
            }]);

        let source = spine.bundle_source().to_string();
        let marrow_at = source
            .find("#asset(\"extra/hello.txt\", \"hi\")")
            .expect("marrow statement emitted");
        let first_document_at = source.find("#document(").expect("a document is emitted");
        assert!(
            marrow_at < first_document_at,
            "prologue marrow must precede every document, got:\n{source}"
        );
    }

    /// `[spine] prelude` names a file inside the scanned content tree (it is
    /// resolved relative to `content_dir`, like `exclude`). It must never be
    /// compiled as a vertebra of its own.
    #[test]
    fn prelude_path_is_excluded_from_the_scan() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(content.join("_lib")).unwrap();
        fs::write(content.join("index.typ"), "= Index\n").unwrap();
        fs::write(content.join("_lib").join("prelude.typ"), "").unwrap();

        let scan =
            SpineScan::run_with_marrow(&content, &[], MARROW_FILE, true, Some("_lib/prelude.typ"))
                .unwrap();

        assert!(
            scan.files.iter().all(|f| !f.ends_with("_lib/prelude.typ")),
            "prelude file must not appear in the scanned files: {:?}",
            scan.files
        );
    }
}
