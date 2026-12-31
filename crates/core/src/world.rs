use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::{RESERVED_INPUT_KEY, RESERVED_VERSION_INPUT_KEY};
use crate::diagnostics::DiagnosticReport;
use crate::keyed_store::KeyedStore;
use crate::packages::PackageResolver;
use crate::reticulate::VertebraInjection;
use crate::synth::source_injector::{InlineContext, SPINE_FIELDS, SourceInjector, Synthesized};
use crate::synth::source_map::{AuthoredFile, SourceMap};
use crate::synth::typst_literal::TypstLiteral;
use crate::{Result, RheoError};
use chrono::{Datelike, Local};
use codespan_reporting::files::{Error as CodespanError, Files};
use parking_lot::Mutex;
use typst::diag::{FileError, FileResult};
use typst::foundations::{Bytes, Datetime, Dict, Value};
use typst::syntax::{FileId, Lines, RootedPath, Source, VirtualPath, VirtualRoot};
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;
use typst::{Library, LibraryExt, World};
use typst_kit::fonts::FontStore;
use typst_library::Feature;
use typst_library::foundations::{Duration, Target};
use typst_library::visualize::ImageElem;

/// Build sys.inputs Dict for Typst compilation.
///
/// Three sources. `rheo-context` is rheo's own, carrying the output format
/// (surfaced ONLY via `rheo-context.target`, read by the `rheo.typ` helpers —
/// there is no separate `rheo-target` key). `stores` are opaque
/// [`KeyedStore`]s, each under its own reserved key and present on EVERY
/// compile, so the library hashes the same however their contents move:
/// `rheo-spine` carries `spine`/`spine-flat`; `rheo-ligaments` the previous
/// compile's harvested ligaments, fed back so a narrower compile that skips a
/// vertebra can still answer a cross-vertebra read that vertebra would
/// normally answer (inactive on a full build).
/// `user_inputs` is whatever the project asked for via `rheo.toml [inputs]`
/// and `--input KEY=VALUE`, which is how a build script parameterises a
/// compile — Typst has no environment access, so `sys.inputs` is the only
/// channel there is. `@rheo/rookery`'s `exclude-tags` is the first consumer.
///
/// EVERY USER VALUE IS A STRING, with no coercion. `typst compile --input` hands
/// Typst a string, so rheo must too, or a package written against one spelling
/// misbehaves under the other. `rheo-context` and the stores are the
/// exception, carrying native Typst values rather than strings — a waterline
/// spike found `json.encode`/`json(bytes(..))` silently turns a `datetime`
/// into its `repr()` string form, so neither is ever JSON-encoded.
///
/// `rheo-version` is always seeded, context or not. `rheo-context` and the stores are inserted LAST, so none can be displaced
/// by a user key even if a caller of this library bypasses the CLI's own
/// rejection of rheo's reserved keys.
fn build_inputs(
    rheo_context: Option<&TypstLiteral>,
    user_inputs: &HashMap<String, String>,
    stores: &[&KeyedStore],
) -> Dict {
    let mut dict = Dict::new();
    let reserved = |key: &str| {
        key == RESERVED_INPUT_KEY
            || key == RESERVED_VERSION_INPUT_KEY
            || stores.iter().any(|s| s.kind().input_key == key)
    };
    for (key, value) in user_inputs.iter().filter(|(k, _)| !reserved(k)) {
        dict.insert(key.as_str().into(), Value::Str(value.as_str().into()));
    }
    dict.insert(
        RESERVED_VERSION_INPUT_KEY.into(),
        Value::Str(env!("CARGO_PKG_VERSION").into()),
    );
    if let Some(ctx) = rheo_context {
        dict.insert(RESERVED_INPUT_KEY.into(), ctx.to_value());
    }
    for store in stores {
        dict.insert(
            store.kind().input_key.into(),
            Value::dynamic((*store).clone()),
        );
    }
    dict
}

/// `ctx` without its `spine`/`spine-flat` fields, and those fields as the
/// spine store's entries. `None` (no context) yields an inactive store.
fn split_spine(ctx: Option<&TypstLiteral>) -> (Option<TypstLiteral>, KeyedStore) {
    let Some(ctx) = ctx else {
        return (None, KeyedStore::spine(None));
    };
    let Some((rest, TypstLiteral::Dict(spine))) = ctx.partition_fields(&SPINE_FIELDS) else {
        return (Some(ctx.clone()), KeyedStore::spine(Some(Vec::new())));
    };
    let entries = spine
        .into_iter()
        .map(|(k, v)| (k.into(), v.to_value()))
        .collect();
    (Some(rest), KeyedStore::spine(Some(entries)))
}

/// Scan the fonts a compile can use: Typst's embedded faces, the system's
/// (unless `TYPST_IGNORE_SYSTEM_FONTS` is set), then each configured directory.
///
/// The system scan is slow enough to be worth doing once per build rather than
/// once per world — hence [`WorldSpec::fonts`].
pub fn scan_fonts(font_dirs: &[PathBuf]) -> FontStore {
    if !font_dirs.is_empty() {
        tracing::info!(dirs = ?font_dirs, "loading fonts from {} additional directories", font_dirs.len());
    }
    let include_system_fonts = std::env::var("TYPST_IGNORE_SYSTEM_FONTS").is_err();
    let mut fonts = FontStore::new();
    fonts.extend(typst_kit::fonts::embedded());
    if include_system_fonts {
        fonts.extend(typst_kit::fonts::system());
    }
    for dir in font_dirs {
        fonts.extend(typst_kit::fonts::scan(dir));
    }
    fonts
}

/// Everything a [`RheoWorld`] needs beyond its root and its main file.
///
/// Every field defaults to "unset", so a caller sets only what it means and
/// spreads the rest (`..WorldSpec::default()`) — which also keeps a later field
/// addition from breaking it.
#[derive(Default)]
pub struct WorldSpec {
    /// Output format name; `Some` also enables the `target()` polyfill.
    pub format_name: Option<String>,
    /// Plugin-contributed Typst library code, injected after the core prelude.
    pub plugin_library: Option<String>,
    /// In-memory source served for the main file instead of reading from disk.
    pub virtual_main_source: Option<String>,
    /// Where every byte of `virtual_main_source` came from — an authored
    /// marrow file, or Typst rheo generated. Empty (resolves nothing) when
    /// `virtual_main_source` is unset or carries no attributable marrow.
    pub virtual_main_map: SourceMap,
    /// Per-vertebra rewritten sources from the Mould stage, keyed by
    /// project-relative include path. Shared rather than copied: one build
    /// compiles the same overlay once per format, and again on a second pass.
    pub source_overlay: Arc<HashMap<String, String>>,
    /// Per-vertebra prelude/epilogue injections, keyed the same way and shared
    /// for the same reason.
    pub rheo_context: Arc<HashMap<String, VertebraInjection>>,
    /// The file-independent context seeded onto `sys.inputs.rheo-context`,
    /// minus `spine`/`spine-flat`, which go to `sys.inputs.rheo-spine`.
    pub global_context: Option<TypstLiteral>,
    /// A previous compile's harvested ligaments, seeded onto
    /// `sys.inputs.rheo-ligaments` when present. `None` leaves the key
    /// entirely absent — the ordinary case today, since nothing yet narrows
    /// which vertebrae compile.
    pub ligaments: Option<crate::build::Ligaments>,
    /// Project-supplied `sys.inputs` keys, from `rheo.toml [inputs]` and
    /// `--input KEY=VALUE`. Values are always strings. A key equal to
    /// one of rheo's reserved keys is ignored rather than honoured.
    pub user_inputs: HashMap<String, String>,
    /// Extra font directories to scan. Ignored when `fonts` is set — that store
    /// was scanned with these directories already.
    pub font_dirs: Vec<PathBuf>,
    /// A font store scanned once and shared across a build's worlds. `None`
    /// scans one for this world alone.
    pub fonts: Option<Arc<FontStore>>,
    /// The per-build package resolver. `None` builds a default one, which routes
    /// exactly as rheo did before namespaces were configurable.
    pub packages: Option<Arc<PackageResolver>>,
    /// Swap Typst's HTML image rule for one that emits `rheo-asset:`
    /// placeholders; the HTML plugin only.
    pub image_assets: bool,
    /// Write `global_context` into the served Typst as literals instead of
    /// seeding it onto `sys.inputs`, for a compiler that cannot be handed it.
    pub inline_context: bool,
    /// Unsaved texts served in place of files on disk, keyed like
    /// `source_overlay`, which outranks them.
    pub buffers: HashMap<String, String>,
}

/// A file as rheo hands it to Typst with its context inlined — what a language
/// server gives its own Typst compiler in place of the file on disk.
pub struct LspPage {
    pub text: String,
    map: SourceMap,
}

impl LspPage {
    /// Translate a byte range in `text` to the authored file it came from and
    /// the range within it; `None` for rheo's own text.
    pub fn resolve(
        &self,
        range: &std::ops::Range<usize>,
    ) -> Option<(&str, std::ops::Range<usize>)> {
        self.map
            .resolve(range)
            .map(|(file, range)| (file.name.as_str(), range))
    }

    /// How many lines of rheo's own text precede the first line of the
    /// authored file `name`; `None` when this page does not carry it.
    pub fn line_delta(&self, name: &str) -> Option<usize> {
        let start = self.map.authored_start(name)?;
        Some(self.text[..start].matches('\n').count())
    }
}

/// A span resolved by [`RheoWorld::locate`].
pub(crate) struct Located {
    pub id: FileId,
    pub range: std::ops::Range<usize>,
    pub authored: Option<(AuthoredFile, std::ops::Range<usize>)>,
}

/// A simple World implementation for rheo compilation.
pub struct RheoWorld {
    root: PathBuf,
    main: FileId,
    library: LazyHash<Library>,
    /// The stores on `sys.inputs`; `file` answers their token paths.
    ligaments: KeyedStore,
    spine: KeyedStore,
    /// Shared with every other world of the same build: scanning the system's
    /// fonts is the expensive part of building one, and the result is identical
    /// across a build's plugins and passes.
    fonts: Arc<FontStore>,
    packages: Arc<PackageResolver>,
    slots: Mutex<HashMap<FileId, FileSlot>>,
    /// Output format name for polyfill injection.
    /// None = no polyfill.
    format_name: Option<String>,
    /// Plugin-contributed Typst library code, injected after core prelude.
    plugin_library: Option<String>,
    /// In-memory source for the main file. When set, the world serves this
    /// content for the main FileId instead of reading from disk.
    virtual_main_source: Option<String>,
    /// Where every byte of `virtual_main_source` came from. See
    /// [`WorldSpec::virtual_main_map`].
    virtual_main_map: SourceMap,
    /// Per-vertebra source overlay from the Mould stage, keyed by project-relative
    /// include path (e.g. `content/intro.typ`). When an included file matches, the
    /// world serves the rewritten source instead of reading it from disk.
    source_overlay: Arc<HashMap<String, String>>,
    /// Per-vertebra Typst injections (prelude + epilogue), keyed by
    /// project-relative include path. The prelude is prepended to each
    /// matching vertebra's served source so authored Typst can read
    /// `rheo-context` (its handle and the spine); the epilogue (a metadata
    /// beacon, when emitted for the layout) is appended after it.
    rheo_context: Arc<HashMap<String, VertebraInjection>>,
    /// Set, the context is written into served Typst rather than `sys.inputs`.
    inline_context: Option<InlineContext>,
    /// See [`WorldSpec::buffers`].
    buffers: HashMap<String, String>,
    /// Everything this world's compiles have reported, resolved against it and
    /// waiting to be rendered. Errors also travel out through `RheoError`, but
    /// warnings have no other way out, and core renders neither.
    diagnostics: Mutex<DiagnosticReport>,
}

struct FileSlot {
    source: Option<Source>,
    file: Option<Bytes>,
    /// Where every byte of `source`'s text came from, so a diagnostic can be
    /// attributed to the authored file it carries. Empty (resolves nothing)
    /// for a slot with no source, or one whose text is served verbatim.
    map: SourceMap,
}

/// The package-qualified name of a file in a package, `@ns/name:ver/path`.
/// Both the source-map key and the diagnostic display name are built from
/// this, so the two cannot drift apart.
fn package_qualified(spec: &typst_syntax::package::PackageSpec, vpath: &VirtualPath) -> String {
    format!("{spec}{}", vpath.get_with_slash())
}

impl RheoWorld {
    /// Assemble a world once `root` and `main` are resolved — the part both
    /// constructors below share.
    fn assemble(root: PathBuf, main: FileId, spec: WorldSpec) -> Self {
        let ligaments = KeyedStore::ligaments(spec.ligaments.as_ref());
        let inline_context = spec
            .inline_context
            .then(|| spec.global_context.as_ref().map(InlineContext::new))
            .flatten();
        // Inlined, neither the context nor the spine store rides on
        // `sys.inputs`: the served text must compile without them.
        let (context, spine) = match inline_context {
            Some(_) => (None, KeyedStore::spine(None)),
            None => split_spine(spec.global_context.as_ref()),
        };
        let stores: &[&KeyedStore] = match inline_context {
            Some(_) => &[&ligaments],
            None => &[&ligaments, &spine],
        };
        let mut library = Library::builder()
            .with_features([Feature::Html, Feature::Bundle].into_iter().collect())
            .with_inputs(build_inputs(context.as_ref(), &spec.user_inputs, stores))
            .build();

        if spec.image_assets {
            let rules = &mut library.rules;
            rules.replace::<ImageElem>(Target::Html, crate::image_assets::IMAGE_PLACEHOLDER_RULE);
        }

        Self {
            root,
            main,
            library: LazyHash::new(library),
            ligaments,
            spine,
            // A build that compiles several formats scans once and passes the
            // store in; a lone world scans for itself.
            fonts: spec
                .fonts
                .unwrap_or_else(|| Arc::new(scan_fonts(&spec.font_dirs))),
            // A caller that built one per build passes it in; otherwise a
            // default resolver reproduces today's routing exactly.
            packages: spec
                .packages
                .unwrap_or_else(|| Arc::new(PackageResolver::new(&HashMap::new()))),
            slots: Mutex::new(HashMap::new()),
            format_name: spec.format_name,
            plugin_library: spec.plugin_library,
            virtual_main_source: spec.virtual_main_source,
            virtual_main_map: spec.virtual_main_map,
            source_overlay: spec.source_overlay,
            rheo_context: spec.rheo_context,
            inline_context,
            buffers: spec.buffers,
            diagnostics: Mutex::new(DiagnosticReport::default()),
        }
    }

    /// Create a new world for compiling a single file.
    pub fn new(root: &Path, main_file: &Path, spec: WorldSpec) -> Result<Self> {
        let root = crate::util::path::canonicalize_path(root)?;
        let main_path = crate::util::path::canonicalize_path(main_file)?;

        let main_vpath = VirtualPath::virtualize(&root, &main_path).map_err(|e| {
            RheoError::path(
                &main_path,
                format!("main file must be within root directory: {}", e),
            )
        })?;
        let main = RootedPath::new(VirtualRoot::Project, main_vpath).intern();

        Ok(Self::assemble(root, main, spec))
    }

    /// Create a world for bundle spine compilation with a synthesized in-memory main.
    ///
    /// The caller passes the moulded spine: the synthesized main source, a
    /// per-vertebra source overlay (rewritten sources keyed by include path), and
    /// per-vertebra `rheo-context` injections (keyed the same way). The world
    /// serves the main for the synthetic main file ID, each overlay entry for
    /// its vertebra, and wraps the matching source with its prelude/epilogue —
    /// all bypassing disk. It also seeds `sys.inputs.rheo-context` with the
    /// global (spine) context, so packages can detect a rheo build and reach
    /// the shared spine without depending on the per-file `#let rheo-context`.
    pub fn new_for_bundle(root: &Path, main_source: String, spec: WorldSpec) -> Result<Self> {
        let root = crate::util::path::canonicalize_path(root)?;

        // Synthetic path — does not exist on disk; world serves it from memory.
        let main_vpath = VirtualPath::new(crate::util::constants::BUNDLE_MAIN_PATH)
            .expect("the bundle main path is a valid virtual path");
        let main = RootedPath::new(VirtualRoot::Project, main_vpath).intern();

        // The moulded main is this constructor's whole reason to exist, so it
        // stays a named parameter rather than riding on the spec.
        Ok(Self::assemble(
            root,
            main,
            WorldSpec {
                virtual_main_source: Some(main_source),
                ..spec
            },
        ))
    }

    /// Reset the file cache for incremental compilation.
    pub fn reset(&self) {
        self.slots.lock().clear();
    }

    /// Change the main file for this world, invalidating only main-file-dependent slots.
    ///
    /// Only the outgoing and incoming main file slots are invalidated. All other slots
    /// (shared imports, packages) are deterministic given `format_name` and `root`, so
    /// they remain valid across per-file compilations.
    pub fn set_main(&mut self, main_file: &Path) -> Result<()> {
        let old_main = self.main;
        let main_path = crate::util::path::canonicalize_path(main_file)?;

        let main_vpath = VirtualPath::virtualize(&self.root, &main_path).map_err(|e| {
            RheoError::path(
                &main_path,
                format!("main file must be within root directory: {}", e),
            )
        })?;
        let rooted_path = RootedPath::new(VirtualRoot::Project, main_vpath);
        self.main = rooted_path.intern();

        let mut slots = self.slots.lock();
        slots.remove(&old_main);
        slots.remove(&self.main);

        Ok(())
    }

    /// Wrap `text` as a `Source` for `id` and cache it, alongside the map
    /// back to whatever authored file(s) `text` carries, in `slots` — the
    /// shape every in-memory-served file (main, overlay, the metadata
    /// module) needs.
    fn cache_source(&self, id: FileId, text: String, map: SourceMap) -> Source {
        // Through the content-addressed parse cache rather than `Source::new`:
        // a world is built fresh per compile, so `slots` starts empty on every
        // `watch` rebuild, and re-parsing a vertebra whose moulded text is
        // byte-for-byte what it was is what that costs.
        let source = crate::parser::cache::source(id, text);
        // A slot may already exist holding only the file's bytes, left by a
        // `read()` of this file before Typst asked for its source. Fill that
        // slot rather than skip it, or the source goes uncached and its map
        // stays empty, so every span in it reports as rheo-generated.
        let mut slots = self.slots.lock();
        let slot = slots.entry(id).or_insert_with(|| FileSlot {
            source: None,
            file: None,
            map: SourceMap::default(),
        });
        if slot.source.is_none() {
            slot.source = Some(source.clone());
            slot.map = map;
        }
        source
    }

    /// The map back to the authored file(s) the source served for `id`
    /// carries. Empty (resolves nothing) when `id` has no slot yet.
    pub fn source_map(&self, id: FileId) -> SourceMap {
        self.slots
            .lock()
            .get(&id)
            .map(|slot| slot.map.clone())
            .unwrap_or_default()
    }

    /// Where `span` lands: its file and range in the text Typst saw, plus the
    /// authored file and range those bytes came from, unless rheo generated
    /// them. `None` for a detached span.
    pub(crate) fn locate(&self, span: typst::syntax::DiagSpan) -> Option<Located> {
        let id = span.id()?;
        let range = typst::WorldExt::range(self, span)?;
        let authored = self
            .source_map(id)
            .resolve(&range)
            .map(|(file, range)| (file.clone(), range));
        Some(Located {
            id,
            range,
            authored,
        })
    }

    fn path_for_id(&self, id: FileId) -> FileResult<PathBuf> {
        if id.vpath().get_with_slash().starts_with("<") {
            return Err(FileError::NotFound(
                id.vpath().get_with_slash().to_string().into(),
            ));
        }

        if let VirtualRoot::Package(spec) = id.root() {
            let fs_root = self.packages.obtain(spec).map_err(FileError::from)?;
            return fs_root.resolve(id.vpath());
        }

        let path = id
            .vpath()
            .realize(&self.root)
            .map_err(|_| FileError::NotFound(id.vpath().get_with_slash().to_string().into()))?;

        Ok(path)
    }

    pub fn lookup(&self, id: FileId) -> Lines<String> {
        if let Some(slot) = self.slots.lock().get(&id)
            && let Some(source) = &slot.source
        {
            return source.lines().clone();
        }

        if let Ok(source) = World::source(self, id) {
            return source.lines().clone();
        }

        if let Some(slot) = self.slots.lock().get(&id)
            && let Some(bytes) = &slot.file
        {
            let text = std::str::from_utf8(bytes.as_slice()).unwrap_or("");
            return Lines::new(text.to_string());
        }

        Lines::new(String::new())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Compile the current main file to an HTML document.
    pub fn compile_html(&self) -> crate::Result<typst_html::HtmlDocument> {
        use typst::diag::SourceDiagnostic;

        tracing::info!("compiling to HTML");
        let result = typst::compile::<typst_html::HtmlDocument>(self);
        let filter = |w: &SourceDiagnostic| {
            !w.message
                .contains("html export is under active development and incomplete")
        };
        self.finish(result, Some(filter))
    }

    /// Compile the current main file to a paged (PDF) document.
    pub fn compile_pdf(&self) -> crate::Result<typst_layout::PagedDocument> {
        tracing::info!("compiling to PDF");
        let result = typst::compile::<typst_layout::PagedDocument>(self);
        self.finish(result, None::<fn(&_) -> bool>)
    }

    /// Compile the spine to its per-file outputs.
    ///
    /// Internally this drives Typst's multi-file bundle target, but that is an
    /// implementation detail: nothing user-facing references "bundle".
    pub fn compile_bundle(&self) -> crate::Result<typst_bundle::Bundle> {
        use typst::diag::SourceDiagnostic;

        tracing::debug!("compiling spine via bundle target");
        let result = typst::compile::<typst_bundle::Bundle>(self);
        // Suppress Typst's experimental-feature notice; bundle is internal-only.
        let filter = |w: &SourceDiagnostic| !w.message.contains("bundle export is experimental");
        self.finish(result, Some(filter))
    }

    /// Record a compile's diagnostics against this world and unwrap its output.
    ///
    /// `filter` keeps the warnings it returns `true` for (Typst's own
    /// experimental-feature notices are rheo's business, not the author's).
    /// Errors are recorded too, so a failed compile's diagnostics are as
    /// renderable as a successful one's — the returned [`crate::RheoError`]
    /// carries only their messages.
    fn finish<T, F>(
        &self,
        result: typst::diag::Warned<typst::diag::SourceResult<T>>,
        filter: Option<F>,
    ) -> crate::Result<T>
    where
        F: Fn(&typst::diag::SourceDiagnostic) -> bool,
    {
        let warnings: Vec<_> = match filter {
            Some(keep) => result
                .warnings
                .iter()
                .filter(|w| keep(w))
                .cloned()
                .collect(),
            None => result.warnings.to_vec(),
        };
        self.record(&warnings);
        result.output.map_err(|errors| {
            self.record(&errors);
            crate::diagnostics::compilation_error(&errors)
        })
    }

    /// Resolve `diagnostics` against this world and add them to its log.
    fn record(&self, diagnostics: &[typst::diag::SourceDiagnostic]) {
        if diagnostics.is_empty() {
            return;
        }
        let detached = DiagnosticReport::detach(self, diagnostics);
        self.diagnostics.lock().extend(detached);
    }

    /// Take every diagnostic recorded so far, leaving the log empty.
    pub fn take_diagnostics(&self) -> DiagnosticReport {
        std::mem::take(&mut self.diagnostics.lock())
    }

    /// Create a new world and compile the given file to an HTML document.
    pub fn compile_html_file(
        root: &Path,
        input: &Path,
        format_name: &str,
        plugin_library: Option<String>,
        font_dirs: Vec<PathBuf>,
    ) -> crate::Result<typst_html::HtmlDocument> {
        let world = Self::new(
            root,
            input,
            WorldSpec {
                format_name: Some(format_name.to_string()),
                plugin_library,
                font_dirs,
                ..Default::default()
            },
        )?;
        tracing::info!(input = %input.display(), "compiling to HTML");
        world.compile_html()
    }

    /// Create a new world and compile the given file to a paged (PDF) document.
    pub fn compile_pdf_file(
        root: &Path,
        input: &Path,
        format_name: Option<&str>,
        plugin_library: Option<String>,
        font_dirs: Vec<PathBuf>,
    ) -> crate::Result<typst_layout::PagedDocument> {
        let world = Self::new(
            root,
            input,
            WorldSpec {
                format_name: format_name.map(str::to_string),
                plugin_library,
                font_dirs,
                ..Default::default()
            },
        )?;
        tracing::info!(input = %input.display(), "compiling to PDF");
        world.compile_pdf()
    }

    /// The project-relative key for `id`; a package file gets a `@…`-prefixed one.
    fn rel_key(id: FileId) -> String {
        match id.root() {
            VirtualRoot::Package(spec) => package_qualified(spec, id.vpath()),
            _ => id
                .vpath()
                .get_with_slash()
                .trim_start_matches('/')
                .to_string(),
        }
    }

    /// `id`'s text as Typst sees it — rheo's own modules, the bundle main, or
    /// a file wrapped in whatever this world injects around it — and its map.
    fn synthesize(&self, id: FileId) -> FileResult<Synthesized> {
        let injector = SourceInjector::new(
            self.format_name.as_deref(),
            self.plugin_library.as_deref(),
            &self.rheo_context,
        )
        .with_inline_context(self.inline_context.as_ref());

        // rheo's own template modules, served from memory, never from the
        // project's filesystem: `metadata.typ` for the metadata-helper
        // `#import`s, and `rheo.typ` (also spliced wholesale into the bundle
        // main) as its own module so the `IndexHelper` `#import` reaches
        // `rheo-index-at` — evaluated fresh on import, so its top-level
        // `#show`/`#set` rules never style the importer.
        //
        // A package file is keyed by its package-qualified name, never its
        // bare vpath: the leading `@` keeps it out of the project-relative
        // template, overlay, buffer and injection namespaces, and names it
        // correctly in diagnostics.
        let rel = Self::rel_key(id);
        if let Some(template) = injector.template_at(&rel) {
            return Ok(template);
        }

        // Serve the synthesized virtual main, then any moulded vertebra overlay,
        // from memory — falling back to disk for everything else.
        let text = if id == self.main
            && let Some(ref vm) = self.virtual_main_source
        {
            vm.clone()
        } else if let Some(body) = self
            .source_overlay
            .get(&rel)
            .or_else(|| self.buffers.get(&rel))
        {
            body.clone()
        } else {
            let path = self.path_for_id(id)?;
            fs::read_to_string(&path).map_err(|e| FileError::from_io(e, &path))?
        };

        Ok(match id == self.main {
            true => injector.main(&text, &self.virtual_main_map),
            false => injector.vertebra(&rel, &text),
        })
    }

    /// `path` (project-relative; the bundle main is `rheo_spine.typ`) as this
    /// world hands it to Typst.
    pub(crate) fn lsp_page(&self, path: &str) -> Result<LspPage> {
        let vpath = VirtualPath::new(path).map_err(|e| RheoError::path(path, e.to_string()))?;
        let id = RootedPath::new(VirtualRoot::Project, vpath).intern();
        let Synthesized { text, map } = self
            .synthesize(id)
            .map_err(|e| RheoError::path(path, e.to_string()))?;
        Ok(LspPage { text, map })
    }
}

impl World for RheoWorld {
    fn library(&self) -> &LazyHash<Library> {
        &self.library
    }

    fn book(&self) -> &LazyHash<FontBook> {
        self.fonts.book()
    }

    fn main(&self) -> FileId {
        self.main
    }

    fn source(&self, id: FileId) -> FileResult<Source> {
        if let Some(slot) = self.slots.lock().get(&id)
            && let Some(source) = &slot.source
        {
            return Ok(source.clone());
        }

        let synthesized = self.synthesize(id)?;
        Ok(self.cache_source(id, synthesized.text, synthesized.map))
    }

    fn file(&self, id: FileId) -> FileResult<Bytes> {
        if let Some(token) = self.ligaments.serve(id).or_else(|| self.spine.serve(id)) {
            return Ok(token);
        }
        if let Some(slot) = self.slots.lock().get(&id)
            && let Some(file) = &slot.file
        {
            return Ok(file.clone());
        }

        let bytes = match self.buffers.get(&Self::rel_key(id)) {
            Some(text) => Bytes::new(text.as_bytes().to_vec()),
            None => {
                let path = self.path_for_id(id)?;
                Bytes::new(fs::read(&path).map_err(|e| FileError::from_io(e, &path))?)
            }
        };

        self.slots.lock().entry(id).or_insert_with(|| FileSlot {
            source: None,
            file: Some(bytes.clone()),
            map: SourceMap::default(),
        });

        Ok(bytes)
    }

    fn font(&self, index: usize) -> Option<Font> {
        self.fonts.font(index)
    }

    fn today(&self, offset: Option<Duration>) -> Option<Datetime> {
        let now = Local::now();
        let with_offset = match offset {
            None => now,
            Some(duration) => now + chrono::Duration::seconds(duration.seconds() as i64),
        };

        Datetime::from_ymd(
            with_offset.year(),
            with_offset.month().try_into().ok()?,
            with_offset.day().try_into().ok()?,
        )
    }
}

impl<'a> Files<'a> for RheoWorld {
    type FileId = FileId;
    type Name = String;
    type Source = Lines<String>;

    fn name(&'a self, id: FileId) -> std::result::Result<Self::Name, CodespanError> {
        let vpath = id.vpath();
        Ok(if let VirtualRoot::Package(package) = id.root() {
            package_qualified(package, vpath)
        } else {
            vpath
                .realize(&self.root)
                .ok()
                .and_then(|abs| pathdiff::diff_paths(abs, &self.root))
                .as_deref()
                .unwrap_or_else(|| Path::new(vpath.get_without_slash()))
                .to_string_lossy()
                .into()
        })
    }

    fn source(&'a self, id: FileId) -> std::result::Result<Self::Source, CodespanError> {
        Ok(self.lookup(id))
    }

    fn line_index(&'a self, id: FileId, given: usize) -> std::result::Result<usize, CodespanError> {
        let source = self.lookup(id);
        source
            .byte_to_line(given)
            .ok_or_else(|| CodespanError::IndexTooLarge {
                given,
                max: source.len_bytes(),
            })
    }

    fn line_range(
        &'a self,
        id: FileId,
        given: usize,
    ) -> std::result::Result<std::ops::Range<usize>, CodespanError> {
        let source = self.lookup(id);
        source
            .line_to_range(given)
            .ok_or_else(|| CodespanError::LineTooLarge {
                given,
                max: source.len_lines(),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::build::{Ligaments, VertebraLigaments};
    use crate::config::{RESERVED_LIGAMENTS_INPUT_KEY, RESERVED_SPINE_INPUT_KEY};
    use crate::reticulate::handle::Handle;
    use crate::synth::typst_source::TypstStmt;
    use crate::util::constants::METADATA_MODULE_PATH;
    use tempfile::TempDir;

    /// A file served out of a package is synthesized under its
    /// package-qualified name, not its bare vpath.
    #[test]
    fn package_file_keeps_its_package_name() {
        use crate::config::{NamespaceEntry, NamespaceSource, PathSource};
        use crate::packages::PackageResolver;
        use typst_syntax::package::PackageSpec;

        let tmp = TempDir::new().unwrap();
        let pkgs = tmp.path().join("pkgs");
        std::fs::create_dir_all(pkgs.join("core/src")).unwrap();
        std::fs::write(
            pkgs.join("core/typst.toml"),
            "[package]\nname = \"core\"\nversion = \"0.2.2\"\n",
        )
        .unwrap();
        std::fs::write(pkgs.join("core/src/lib.typ"), "#let x = 1\n").unwrap();
        let resolver = PackageResolver::new(&HashMap::from([(
            "ns".to_string(),
            NamespaceEntry::new(
                NamespaceSource::Path(PathSource {
                    root: pkgs,
                    subdir: String::new(),
                }),
                None,
            ),
        )]));

        let root = tmp.path().join("project");
        std::fs::create_dir_all(&root).unwrap();
        let world = RheoWorld::new_for_bundle(
            &root,
            "#document(\"a.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                format_name: Some("html".to_string()),
                packages: Some(Arc::new(resolver)),
                ..Default::default()
            },
        )
        .unwrap();

        let spec: PackageSpec = "@ns/core:0.2.2".parse().unwrap();
        let id = RootedPath::new(
            VirtualRoot::Package(spec),
            VirtualPath::new("src/lib.typ").unwrap(),
        )
        .intern();
        let text = World::source(&world, id).unwrap().text().to_string();
        let at = text.find("#let x").unwrap();
        let map = world.source_map(id);
        let (file, _) = map.resolve(&(at..at + 1)).expect("authored segment");
        assert_eq!(file.name, "@ns/core:0.2.2/src/lib.typ");
    }

    /// `read()` of a project file sees its unsaved editor buffer, not the disk.
    #[test]
    fn file_serves_the_editor_buffer() {
        let tmp = TempDir::new().unwrap();
        std::fs::create_dir_all(tmp.path().join("content")).unwrap();
        std::fs::write(tmp.path().join("content/a.typ"), "on disk").unwrap();
        let world = RheoWorld::new_for_bundle(
            tmp.path(),
            "#document(\"a.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                format_name: Some("html".to_string()),
                buffers: HashMap::from([("content/a.typ".to_string(), "in buffer".to_string())]),
                ..Default::default()
            },
        )
        .unwrap();
        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("content/a.typ").unwrap(),
        )
        .intern();
        assert_eq!(World::file(&world, id).unwrap().as_slice(), b"in buffer");
    }

    /// A bundle world compiling `main` with `ligaments` fed back.
    fn ligament_world(root: &Path, main: String, ligaments: Option<Ligaments>) -> RheoWorld {
        RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                format_name: Some("html".to_string()),
                ligaments,
                ..Default::default()
            },
        )
        .unwrap()
    }

    /// One page attaching one key.
    fn single_attach(page: &str, key: &str, value: Value) -> Ligaments {
        let mut lig = Ligaments::default();
        lig.per_page.insert(
            Handle::new(page),
            VertebraLigaments {
                attaches: vec![(key.to_string(), value)],
                binds: Default::default(),
            },
        );
        lig
    }

    #[test]
    fn serves_moulded_body_overlay_instead_of_disk() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        // Overlay carries a rewritten body; the file itself never exists on disk,
        // so serving it proves the overlay is consulted before the disk read.
        let mut source_overlay = HashMap::new();
        source_overlay.insert(
            "content/intro.typ".to_string(),
            "= Intro <intro:etal>\n".to_string(),
        );
        let world = RheoWorld::new_for_bundle(
            root,
            "#document(\"intro.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                source_overlay: Arc::new(source_overlay),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("content/intro.typ").unwrap(),
        )
        .intern();
        let source = World::source(&world, id).unwrap();
        assert!(source.text().contains("<intro:etal>"));
    }

    #[test]
    fn prepends_rheo_context_prelude_to_matching_vertebra() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        // rheo-context is served from memory; the vertebra need not exist on disk.
        let mut source_overlay = HashMap::new();
        source_overlay.insert("content/intro.typ".to_string(), "= Intro\n".to_string());
        let mut rheo_context = HashMap::new();
        rheo_context.insert(
            "content/intro.typ".to_string(),
            VertebraInjection {
                generated: "#let rheo-context() = (handle: \"intro\", ..sys.inputs.rheo-context)"
                    .to_string(),
                project_prelude: None,
                epilogue: String::new(),
            },
        );
        let world = RheoWorld::new_for_bundle(
            root,
            "#document(\"intro.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                source_overlay: Arc::new(source_overlay),
                rheo_context: Arc::new(rheo_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("content/intro.typ").unwrap(),
        )
        .intern();
        let text = World::source(&world, id).unwrap().text().to_string();
        // The prelude is prepended ahead of the file's own body.
        assert!(text.contains("#let rheo-context() = (handle: \"intro\""));
        assert!(text.find("rheo-context").unwrap() < text.find("= Intro").unwrap());
    }

    /// A vertebra a template `read()`s before Typst evaluates it (a spine
    /// index scanning every page's text, say) still resolves its own spans
    /// to the authored file: the bytes-only slot `read()` leaves behind must
    /// not keep the later source's map from being cached.
    #[test]
    fn vertebra_read_as_bytes_first_still_resolves_as_authored() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let body = "= Intro\n\n#boom(x: 1)\n";
        std::fs::create_dir_all(root.join("content")).unwrap();
        std::fs::write(root.join("content/intro.typ"), body).unwrap();
        let mut rheo_context = HashMap::new();
        rheo_context.insert(
            "content/intro.typ".to_string(),
            VertebraInjection {
                generated: "#let rheo-context() = (handle: \"intro\")".to_string(),
                project_prelude: Some((
                    "_lib/prelude.typ".to_string(),
                    "#let boom(..args) = assert(false)".into(),
                )),
                epilogue: "\n#metadata((handle: \"intro\")) <rheo-meta:intro>\n".to_string(),
            },
        );
        let world = RheoWorld::new_for_bundle(
            root,
            "#document(\"intro.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                rheo_context: Arc::new(rheo_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("content/intro.typ").unwrap(),
        )
        .intern();
        World::file(&world, id).unwrap();
        let text = World::source(&world, id).unwrap().text().to_string();
        let at = text.find("#boom").unwrap();
        let map = world.source_map(id);
        let (file, range) = map.resolve(&(at..at + 5)).expect("authored segment");
        assert_eq!(file.name, "content/intro.typ");
        assert_eq!(range.start, body.find("#boom").unwrap());
    }

    #[test]
    fn appends_rheo_context_epilogue_after_vertebra_body() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let mut source_overlay = HashMap::new();
        source_overlay.insert("content/intro.typ".to_string(), "= Intro\n".to_string());
        let mut rheo_context = HashMap::new();
        rheo_context.insert(
            "content/intro.typ".to_string(),
            VertebraInjection {
                generated: "#let rheo-context() = (handle: \"intro\", ..sys.inputs.rheo-context)"
                    .to_string(),
                project_prelude: None,
                epilogue: "\n#metadata((handle: \"intro\")) <rheo-meta:intro>\n".to_string(),
            },
        );
        let world = RheoWorld::new_for_bundle(
            root,
            "#document(\"intro.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                source_overlay: Arc::new(source_overlay),
                rheo_context: Arc::new(rheo_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new("content/intro.typ").unwrap(),
        )
        .intern();
        let text = World::source(&world, id).unwrap().text().to_string();
        // Order: prelude, then the vertebra's own body, then the epilogue.
        let prelude_at = text.find("#let rheo-context()").unwrap();
        let body_at = text.find("= Intro").unwrap();
        let epilogue_at = text.find("<rheo-meta:intro>").unwrap();
        assert!(prelude_at < body_at);
        assert!(body_at < epilogue_at);
    }

    #[test]
    fn build_inputs_includes_rheo_context_and_no_rheo_target() {
        let ctx = TypstLiteral::Dict(vec![("target".to_string(), TypstLiteral::str("html"))]);
        let dict = build_inputs(Some(&ctx), &HashMap::new(), &[&KeyedStore::ligaments(None)]);
        assert!(dict.contains("rheo-context"));
        // The deprecated top-level key is gone; format lives in rheo-context.target.
        assert!(!dict.contains("rheo-target"));
        // The store is present even with no ligaments (inactive).
        assert!(dict.contains("rheo-ligaments"));

        let empty = build_inputs(None, &HashMap::new(), &[&KeyedStore::ligaments(None)]);
        assert!(!empty.contains("rheo-context"));
        assert!(!empty.contains("rheo-target"));
        for d in [&dict, &empty] {
            assert_eq!(
                d.at("rheo-version".into(), None).unwrap(),
                Value::Str(env!("CARGO_PKG_VERSION").into())
            );
        }
    }

    /// A `datetime` attach value stays a real `datetime` through the store —
    /// the one correctness-critical property of feeding ligaments back as a
    /// native Typst value instead of JSON (see `build_inputs`'s doc comment).
    #[test]
    fn build_inputs_round_trips_native_ligaments_value_including_datetime() {
        use typst::foundations::Datetime;

        let date = Datetime::from_ymd(2024, 1, 1).unwrap();
        let ligaments = single_attach("chapters:intro", "tag:post", Value::Datetime(date));

        let dict = build_inputs(
            None,
            &HashMap::new(),
            &[&KeyedStore::ligaments(Some(&ligaments))],
        );
        assert!(matches!(
            dict.at(RESERVED_LIGAMENTS_INPUT_KEY.into(), None).unwrap(),
            Value::Dyn(_)
        ));

        let tmp = TempDir::new().unwrap();
        let main = r#"
#let pairs = rheo-ligament-get("tag:post")
#assert(pairs.len() == 1)
#assert(pairs.first().page == "chapters:intro")
#assert(type(pairs.first().value) == datetime)
#assert(pairs.first().value == datetime(year: 2024, month: 1, day: 1))
"#
        .to_string();
        ligament_world(tmp.path(), main, Some(ligaments))
            .compile_bundle()
            .expect("datetime must survive the store as a datetime");
    }

    /// No ligaments supplied: the store is still on `sys.inputs`, inactive,
    /// and `get` answers `none`.
    #[test]
    fn build_inputs_keeps_ligaments_key_when_none_supplied() {
        let dict = build_inputs(None, &HashMap::new(), &[&KeyedStore::ligaments(None)]);
        assert!(dict.contains(RESERVED_LIGAMENTS_INPUT_KEY));
        let tmp = TempDir::new().unwrap();
        let world = ligament_world(
            tmp.path(),
            r#"#assert(sys.inputs.at("rheo-ligaments").get("k") == none)"#.to_string(),
            None,
        );
        world.compile_bundle().expect("inactive store answers none");
    }

    /// Two worlds whose ligaments differ in one key's value hash their
    /// `library()` equally: the store's `Hash` is constant, so one key moving
    /// cannot invalidate the whole compile.
    #[test]
    fn ligament_store_keeps_library_hash_stable() {
        let tmp = TempDir::new().unwrap();
        let world = |v: i64| {
            ligament_world(
                tmp.path(),
                String::new(),
                Some(single_attach("a", "k", Value::Int(v))),
            )
        };
        assert_eq!(
            typst::utils::hash128(World::library(&world(1))),
            typst::utils::hash128(World::library(&world(2))),
        );
    }

    /// The guard for the whole design: with comemo's cache shared across
    /// worlds in one process, a changed key must still be seen. `f` is
    /// memoised, so a stale answer would survive if `get` did not track its
    /// token read.
    /// The same guard from inside a `context` block, which compiles with no
    /// module re-evaluation: a closure memoised in the first world captures
    /// that world's store, so `get` must answer from the current library's.
    #[test]
    fn ligament_store_get_sees_a_changed_key_inside_context() {
        let tmp = TempDir::new().unwrap();
        let main = r#"#context { assert(rheo-ligament-get("k").first().value == 1) }"#;
        let compile = |v: i64| {
            let lig = single_attach("a", "k", Value::Int(v));
            ligament_world(tmp.path(), main.to_string(), Some(lig)).compile_bundle()
        };
        compile(1).expect("value 1 satisfies the assertion");
        compile(2).expect_err("stale store served the old value");
    }

    #[test]
    fn ligament_store_get_sees_a_changed_key_across_worlds() {
        use typst::model::Document;
        use typst_bundle::BundleFile;

        let tmp = TempDir::new().unwrap();
        let main = r#"
#let f() = rheo-ligament-get("k").first().value
#document("o.html", format: "html", title: str(f()))[x]
"#;
        let title_for = |v: i64| {
            let world = ligament_world(
                tmp.path(),
                main.to_string(),
                Some(single_attach("a", "k", Value::Int(v))),
            );
            let bundle = world.compile_bundle().unwrap();
            bundle
                .files
                .iter()
                .find_map(|(_, file)| match file {
                    BundleFile::Document(doc) => Some(format!("{:?}", doc.info().title)),
                    _ => None,
                })
                .expect("one document")
        };
        assert!(title_for(1).contains('1'));
        let second = title_for(2);
        assert!(second.contains('2'), "stale cache served: {second}");
    }

    /// A bundle world whose global context lists `n` vertebrae in
    /// `spine-flat` (and `spine`), next to a `target`.
    fn spine_world(root: &Path, main: &str, n: usize) -> RheoWorld {
        let entries: Vec<TypstLiteral> = (0..n)
            .map(|i| {
                TypstLiteral::Dict(vec![(
                    "handle".to_string(),
                    TypstLiteral::str(format!("p{i}")),
                )])
            })
            .collect();
        let global_context = TypstLiteral::Dict(vec![
            ("target".to_string(), TypstLiteral::str("html")),
            ("spine".to_string(), TypstLiteral::Array(entries.clone())),
            ("spine-flat".to_string(), TypstLiteral::Array(entries)),
        ]);
        RheoWorld::new_for_bundle(
            root,
            main.to_string(),
            WorldSpec {
                format_name: Some("html".to_string()),
                global_context: Some(global_context),
                ..Default::default()
            },
        )
        .unwrap()
    }

    /// A two-vertebra bundle whose first vertebra carries the real
    /// `rheo-context()` prelude, context seeded onto `sys.inputs` or inlined.
    fn context_world(root: &Path, inline_context: bool) -> RheoWorld {
        let entries: Vec<TypstLiteral> = ["p0", "p1"]
            .iter()
            .map(|h| {
                TypstLiteral::Dict(vec![
                    ("handle".to_string(), TypstLiteral::str(*h)),
                    (
                        "path".to_string(),
                        TypstLiteral::str(format!("content/{h}.typ")),
                    ),
                ])
            })
            .collect();
        let global_context = TypstLiteral::Dict(vec![
            ("target".to_string(), TypstLiteral::str("html")),
            ("ext".to_string(), TypstLiteral::str("html")),
            ("spine".to_string(), TypstLiteral::Array(entries.clone())),
            ("spine-flat".to_string(), TypstLiteral::Array(entries)),
        ]);
        let vertebra = r#"#assert(rheo-context().handle == "p0")
#assert(rheo-context().target == "html")
#assert(rheo-context().spine-flat.map(e => e.handle) == ("p0", "p1"))
#assert(rheo-context().spine.len() == 2)
"#;
        let injection = VertebraInjection {
            generated: format!(
                "{}\n{}",
                TypstStmt::MetadataHelper,
                TypstStmt::ContextBinding {
                    handle: "p0".into()
                }
            ),
            project_prelude: None,
            epilogue: String::new(),
        };
        let main = format!(
            r#"#assert("rheo-version" in sys.inputs)
#assert(("rheo-context" in sys.inputs) == {seeded})
#assert(("rheo-spine" in sys.inputs) == {seeded})
#assert(_rheo-ctx.ext == "html")
#assert(_rheo-handles() == ("p0", "p1"))
#context assert(rheo-metadata-all().len() == 2)
#document("p0.html", format: "html")[#include "content/p0.typ"]
"#,
            seeded = !inline_context
        );
        RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                format_name: Some("html".to_string()),
                global_context: Some(global_context),
                source_overlay: Arc::new(HashMap::from([(
                    "content/p0.typ".to_string(),
                    vertebra.to_string(),
                )])),
                rheo_context: Arc::new(HashMap::from([("content/p0.typ".to_string(), injection)])),
                inline_context,
                ..Default::default()
            },
        )
        .unwrap()
    }

    /// Inlined, the context reads the same as off `sys.inputs`, with neither
    /// of rheo's context keys on `sys.inputs` at all.
    #[test]
    fn inlined_context_reads_the_same_without_sys_inputs() {
        let tmp = TempDir::new().unwrap();
        for inline_context in [false, true] {
            context_world(tmp.path(), inline_context)
                .compile_bundle()
                .unwrap_or_else(|e| panic!("inline_context {inline_context}: {e}"));
        }
    }

    /// An inlined page says where its authored text starts, in lines.
    #[test]
    fn lsp_page_reports_the_line_its_authored_text_starts_on() {
        let tmp = TempDir::new().unwrap();
        let page = context_world(tmp.path(), true)
            .lsp_page("content/p0.typ")
            .unwrap();
        assert!(!page.text.contains("sys.inputs"));
        let delta = page.line_delta("content/p0.typ").unwrap();
        assert_eq!(
            page.text.lines().nth(delta),
            Some(r#"#assert(rheo-context().handle == "p0")"#)
        );
        let start = page.text.find("rheo-context().target").unwrap();
        let (file, range) = page.resolve(&(start..start + 6)).unwrap();
        assert_eq!(file, "content/p0.typ");
        assert_eq!(range.len(), 6);
    }

    /// The spine leaves `rheo-context` for `rheo-spine`; everything else stays.
    #[test]
    fn spine_moves_from_rheo_context_to_its_store() {
        let tmp = TempDir::new().unwrap();
        let main = r#"
#assert("spine" not in sys.inputs.rheo-context)
#assert("spine-flat" not in sys.inputs.rheo-context)
#assert(sys.inputs.rheo-context.target == "html")
#assert(sys.inputs.rheo-spine.get("spine-flat").len() == 2)
#assert(sys.inputs.rheo-spine.get("spine").len() == 2)
"#;
        spine_world(tmp.path(), main, 2)
            .compile_bundle()
            .expect("the spine is read off rheo-spine");
    }

    /// With no `rheo-context` at all the spine store is still on `sys.inputs`,
    /// inactive.
    #[test]
    fn spine_store_is_present_without_a_context() {
        let tmp = TempDir::new().unwrap();
        ligament_world(
            tmp.path(),
            r#"#assert(sys.inputs.rheo-spine.get("spine-flat") == none)"#.to_string(),
            None,
        )
        .compile_bundle()
        .expect("inactive spine store answers none");
    }

    /// Two worlds whose spines differ hash their `library()` equally, so a
    /// page added or removed cannot invalidate the whole compile.
    #[test]
    fn spine_store_keeps_library_hash_stable() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(
            typst::utils::hash128(World::library(&spine_world(tmp.path(), "", 1))),
            typst::utils::hash128(World::library(&spine_world(tmp.path(), "", 2))),
        );
    }

    /// The ligament store's staleness guard, for the spine: in one process a
    /// `context` block must see the second world's spine, not a memoised
    /// closure's captured store.
    #[test]
    fn spine_store_get_sees_a_changed_spine_inside_context() {
        let tmp = TempDir::new().unwrap();
        let main = r#"#context { assert(sys.inputs.rheo-spine.get("spine-flat").len() == 1) }"#;
        spine_world(tmp.path(), main, 1)
            .compile_bundle()
            .expect("one entry satisfies the assertion");
        spine_world(tmp.path(), main, 2)
            .compile_bundle()
            .expect_err("stale store served the old spine");
    }

    /// The injected `rheo-context()` still carries both spine fields, equal
    /// to what `sys.inputs.rheo-context` held before they moved.
    #[test]
    fn rheo_context_binding_still_carries_the_spine() {
        let tmp = TempDir::new().unwrap();
        let binding = TypstStmt::ContextBinding {
            handle: "p0".into(),
        };
        let main = format!(
            r#"#let rheo-metadata(handle) = (:)
{binding}
#assert(rheo-context().spine-flat == ((handle: "p0"), (handle: "p1")))
#assert(rheo-context().spine == rheo-context().spine-flat)
#assert(rheo-context().target == "html")
#assert(rheo-context().handle == "p0")
"#
        );
        spine_world(tmp.path(), &main, 2)
            .compile_bundle()
            .expect("rheo-context() composes the spine from its store");
    }

    /// A user key named `rheo-spine` is ignored, not honoured.
    #[test]
    fn build_inputs_protects_rheo_spine_from_user_override() {
        let mut hostile = HashMap::new();
        hostile.insert(RESERVED_SPINE_INPUT_KEY.to_string(), "forged".to_string());
        let dict = build_inputs(None, &hostile, &[&KeyedStore::spine(None)]);
        assert!(matches!(
            dict.at(RESERVED_SPINE_INPUT_KEY.into(), None).unwrap(),
            Value::Dyn(_)
        ));
    }

    /// A user key named `rheo-ligaments` is ignored, not honoured — the same
    /// protection `rheo-context` already gets.
    #[test]
    fn build_inputs_protects_rheo_ligaments_from_user_override() {
        let mut hostile = HashMap::new();
        hostile.insert(
            RESERVED_LIGAMENTS_INPUT_KEY.to_string(),
            "forged".to_string(),
        );
        let dict = build_inputs(
            None,
            &hostile,
            &[&KeyedStore::ligaments(Some(&Ligaments::default()))],
        );
        assert_ne!(
            dict.at(RESERVED_LIGAMENTS_INPUT_KEY.into(), None).unwrap(),
            Value::Str("forged".into()),
        );
    }

    /// Project-supplied inputs reach `sys.inputs` as STRINGS, and cannot displace
    /// the one key rheo owns however hard a caller tries. The second half is the
    /// point of the test: `RESERVED_INPUT_KEY` is rejected by the CLI, and this
    /// asserts the library refuses it too, so a caller bypassing the CLI cannot
    /// hand every package a forged spine.
    #[test]
    fn build_inputs_carries_user_inputs_and_protects_rheo_context() {
        let ctx = TypstLiteral::Dict(vec![("target".to_string(), TypstLiteral::str("html"))]);
        let mut user = HashMap::new();
        user.insert(
            "rookery-exclude".to_string(),
            "private,protected".to_string(),
        );
        user.insert("empty-is-fine".to_string(), String::new());

        let dict = build_inputs(Some(&ctx), &user, &[&KeyedStore::ligaments(None)]);
        assert_eq!(
            dict.at("rookery-exclude".into(), None).unwrap(),
            Value::Str("private,protected".into()),
        );
        assert_eq!(
            dict.at("empty-is-fine".into(), None).unwrap(),
            Value::Str("".into())
        );
        assert!(dict.contains(RESERVED_INPUT_KEY));

        // A user key named `rheo-context` is IGNORED, not honoured: the value under
        // that key must still be rheo's own dict, never the user's string.
        let mut hostile = HashMap::new();
        hostile.insert(RESERVED_INPUT_KEY.to_string(), "forged".to_string());
        let dict = build_inputs(Some(&ctx), &hostile, &[&KeyedStore::ligaments(None)]);
        assert_ne!(
            dict.at(RESERVED_INPUT_KEY.into(), None).unwrap(),
            Value::Str("forged".into()),
        );

        // With no rheo context at all it is simply absent — a user key cannot
        // conjure one into being either.
        let dict = build_inputs(None, &hostile, &[&KeyedStore::ligaments(None)]);
        assert!(!dict.contains(RESERVED_INPUT_KEY));
    }

    /// `#set document(date: auto)` stays `Smart::Auto` in the bundle's real
    /// `DocumentInfo`; `datetime.today()` resolves to a concrete, build-time
    /// date. Anything that syndicates a vertebra's date (e.g. a feed
    /// package) sees `datetime.today()` change on every build.
    #[test]
    fn document_date_auto_and_today_resolve_in_bundle_info() {
        use typst::foundations::Smart;
        use typst_bundle::BundleFile;
        use typst_library::model::Document;

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let main = r#"
#document("auto.html", format: "html")[
  #set document(date: auto)
  Auto date page.
]

#document("today.html", format: "html")[
  #set document(date: datetime.today())
  Today date page.
]
"#
        .to_string();

        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let bundle = world.compile_bundle().unwrap();

        let mut checked_auto = false;
        let mut checked_today = false;
        for (path, file) in bundle.files.iter() {
            let BundleFile::Document(doc) = file else {
                continue;
            };
            let info = doc.info();
            if path.get_without_slash().contains("auto") {
                assert_eq!(
                    info.date,
                    Smart::Auto,
                    "`date: auto` should stay Smart::Auto in DocumentInfo, not resolve to a concrete date"
                );
                checked_auto = true;
            } else if path.get_without_slash().contains("today") {
                match info.date {
                    Smart::Custom(Some(_)) => {}
                    other => panic!(
                        "expected datetime.today() to resolve to a concrete date in DocumentInfo, got {other:?}"
                    ),
                }
                checked_today = true;
            }
        }
        assert!(
            checked_auto && checked_today,
            "both documents must be found in the bundle"
        );
    }

    /// `rheo-metadata` is in scope at bundle-root (marrow) scope, not just
    /// each vertebra's own prelude, so a `.marrow.typ` can call it directly.
    #[test]
    fn rheo_metadata_is_callable_from_marrow_scope() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let mut source_overlay = HashMap::new();
        source_overlay.insert(
            "content/intro.typ".to_string(),
            "#set document(title: [Intro Title])\n= Intro\n".to_string(),
        );

        // Hand-built the same shape `VirtualSpine::vertebra_injections` produces
        // for an `OnePerVertebra` layout: `rheo-metadata` + `rheo-context()` as
        // the prelude, the metadata beacon as the epilogue.
        let mut rheo_context = HashMap::new();
        rheo_context.insert(
            "content/intro.typ".to_string(),
            VertebraInjection {
                generated: format!(
                    "{}\n\n{}",
                    TypstStmt::MetadataHelper,
                    TypstStmt::ContextBinding {
                        handle: "intro".into()
                    }
                ),
                project_prelude: None,
                epilogue: format!(
                    "\n{}\n",
                    TypstStmt::MetadataBeacon {
                        handle: "intro".into()
                    }
                ),
            },
        );

        // Main: one vertebra document (so its beacon epilogue is emitted),
        // followed by marrow-scope Typst calling `rheo-metadata` directly.
        let main = r#"
#document("intro.html", format: "html")[
  #include "content/intro.typ"
]

#context { assert(rheo-metadata("intro").title != none) }
"#
        .to_string();

        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                source_overlay: Arc::new(source_overlay),
                rheo_context: Arc::new(rheo_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        world
            .compile_bundle()
            .expect("rheo-metadata must be callable from marrow scope");
    }

    /// `rheo-metadata-impl` falls back to the ligament-harvested beacon dict
    /// when the live `query(label("rheo-meta:" + handle))` finds nothing —
    /// the shape of a narrower compile that skipped the queried vertebra
    /// entirely. Only `second` compiles here; `intro` has no `#document` at
    /// all, so its beacon dict comes purely from `WorldSpec::ligaments`.
    #[test]
    fn rheo_metadata_falls_back_to_ligaments_when_live_beacon_absent() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let mut source_overlay = HashMap::new();
        source_overlay.insert("content/second.typ".to_string(), "= Second\n".to_string());

        let mut rheo_context = HashMap::new();
        rheo_context.insert(
            "content/second.typ".to_string(),
            VertebraInjection {
                generated: format!(
                    "{}\n\n{}",
                    TypstStmt::MetadataHelper,
                    TypstStmt::ContextBinding {
                        handle: "second".into()
                    }
                ),
                project_prelude: None,
                epilogue: String::new(),
            },
        );

        let mut beacon_value = Dict::new();
        beacon_value.insert("handle".into(), Value::Str("intro".into()));
        beacon_value.insert("title".into(), Value::Str("Intro Title".into()));
        let mut per_page = HashMap::new();
        per_page.insert(
            Handle::new("intro"),
            VertebraLigaments {
                attaches: vec![("rheo-meta:intro".to_string(), Value::Dict(beacon_value))],
                binds: Default::default(),
            },
        );
        let ligaments = Ligaments { per_page };

        let main = r#"
#document("second.html", format: "html")[
  #include "content/second.typ"
]

#context { assert(rheo-metadata("intro").title == "Intro Title") }
"#
        .to_string();

        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                source_overlay: Arc::new(source_overlay),
                rheo_context: Arc::new(rheo_context),
                format_name: Some("html".to_string()),
                ligaments: Some(ligaments),
                ..Default::default()
            },
        )
        .unwrap();

        world.compile_bundle().expect(
            "rheo-metadata must fall back to the ligament-harvested beacon dict \
             when the live query finds nothing",
        );
    }

    /// `rheo-ligament-get` returns `none` when `rheo-ligaments` is absent
    /// from `sys.inputs` entirely — the ordinary compile today, since
    /// nothing yet supplies `WorldSpec::ligaments`.
    #[test]
    fn rheo_ligament_get_returns_none_without_ligaments_input() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let main = r#"#assert(rheo-ligament-get("tag:post") == none)"#.to_string();
        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        world
            .compile_bundle()
            .expect("rheo-ligament-get must return none with no ligaments supplied");
    }

    /// With ligaments supplied, `rheo-ligament-get` tells "nothing attached
    /// this key" (an empty array) from "the key was attached" (the right
    /// `(page, value)` pairs) — the `none`-vs-empty-array distinction is
    /// load-bearing.
    #[test]
    fn rheo_ligament_get_distinguishes_unknown_key_from_known_key() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let mut per_page = HashMap::new();
        per_page.insert(
            Handle::new("a"),
            VertebraLigaments {
                attaches: vec![("tag:post".to_string(), Value::Str("A".into()))],
                binds: Default::default(),
            },
        );
        let ligaments = Ligaments { per_page };

        let main = r#"
#assert(rheo-ligament-get("unknown-key") == ())
#let pairs = rheo-ligament-get("tag:post")
#assert(pairs.len() == 1)
#assert(pairs.first().page == "a")
#assert(pairs.first().value == "A")
"#
        .to_string();
        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                format_name: Some("html".to_string()),
                ligaments: Some(ligaments),
                ..Default::default()
            },
        )
        .unwrap();

        world.compile_bundle().expect(
            "rheo-ligament-get must return an empty array for an unknown key and the right \
             pairs for a known one",
        );
    }

    /// `rheo-link-rule` resolves a cross-vertebra href purely from
    /// `_rheo-handles()` (`sys.inputs.rheo-spine.get("spine-flat")`), which lists
    /// the WHOLE spine regardless of which vertebrae actually compiled this
    /// time — so it needs no ligaments to build the right href for a handle
    /// that is not otherwise part of this compile. No ligaments are supplied
    /// here at all, and link resolution does not consult them: the handle
    /// list alone is enough.
    #[test]
    fn rheo_link_rule_resolves_handle_absent_from_this_compile() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let global_context = TypstLiteral::Dict(vec![
            ("ext".to_string(), TypstLiteral::str("html")),
            (
                "spine-flat".to_string(),
                TypstLiteral::Array(vec![
                    TypstLiteral::Dict(vec![
                        ("handle".to_string(), TypstLiteral::str("a")),
                        ("path".to_string(), TypstLiteral::str("content/a.typ")),
                    ]),
                    TypstLiteral::Dict(vec![
                        ("handle".to_string(), TypstLiteral::str("b")),
                        ("path".to_string(), TypstLiteral::str("content/b.typ")),
                    ]),
                ]),
            ),
        ]);

        // "a" is listed in spine-flat but never compiled in this bundle at
        // all (no #document for it anywhere in `main`) — the shape of a
        // narrower compile that skipped it.
        let main = r#"
#assert(rheo-link-rule("b")(link(<a>)[A]) == link("./a.html")[A])
"#
        .to_string();

        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                global_context: Some(global_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        world.compile_bundle().expect(
            "rheo-link-rule must resolve a handle absent from this compile using spine-flat \
             alone, with no ligaments involved",
        );
    }

    /// The companion `rheo-metadata-all()` — marrow-scope only (never in the
    /// per-vertebra prelude) — returns one entry per `spine-flat` vertebra.
    #[test]
    fn rheo_metadata_all_returns_one_entry_per_vertebra() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let global_context = TypstLiteral::Dict(vec![(
            "spine-flat".to_string(),
            TypstLiteral::Array(vec![
                TypstLiteral::Dict(vec![
                    ("handle".to_string(), TypstLiteral::str("intro")),
                    ("path".to_string(), TypstLiteral::str("content/intro.typ")),
                    ("title".to_string(), TypstLiteral::str("Intro")),
                ]),
                TypstLiteral::Dict(vec![
                    ("handle".to_string(), TypstLiteral::str("second")),
                    ("path".to_string(), TypstLiteral::str("content/second.typ")),
                    ("title".to_string(), TypstLiteral::str("Second")),
                ]),
            ]),
        )]);

        let main = "#context { assert(rheo-metadata-all().len() == 2) }\n".to_string();

        let world = RheoWorld::new_for_bundle(
            root,
            main,
            WorldSpec {
                global_context: Some(global_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        world
            .compile_bundle()
            .expect("rheo-metadata-all() must return one entry per spine-flat vertebra");
    }

    /// The synthetic module `MetadataHelper`/`MetadataAllHelper`/
    /// `HandleTitleHelper` `#import` from is served at `METADATA_MODULE_PATH`
    /// without existing on disk, defining all three names those imports name.
    #[test]
    fn serves_synthetic_metadata_module_for_import() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();

        let world = RheoWorld::new_for_bundle(
            root,
            "#document(\"a.html\", format: \"html\")[]".to_string(),
            WorldSpec {
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let id = RootedPath::new(
            VirtualRoot::Project,
            VirtualPath::new(METADATA_MODULE_PATH).unwrap(),
        )
        .intern();
        let text = World::source(&world, id).unwrap().text().to_string();
        assert!(text.contains("rheo-metadata-impl"));
        assert!(text.contains("rheo-metadata-all"));
        assert!(text.contains("rheo-handle-title"));
    }

    /// End-to-end behavioural check standing in for the exact-rendered-text
    /// unit tests `typst_source.rs` used to pin: a real `VirtualSpine`'s
    /// production-generated vertebra injections let one vertebra resolve
    /// another's live title via `(rheo-context().metadata-of)(handle)`.
    #[test]
    fn metadata_of_resolves_another_vertebras_beacon_end_to_end() {
        use crate::reticulate::{SpineLayout, SpineScan, VirtualSpine};

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let content = root.join("content");
        fs::create_dir_all(&content).unwrap();
        fs::write(
            content.join("intro.typ"),
            "#set document(title: [Intro Title])\n= Intro\n",
        )
        .unwrap();
        fs::write(
            content.join("second.typ"),
            "#context { assert((rheo-context().metadata-of)(\"intro\").title != none) }\n= Second\n",
        )
        .unwrap();

        let scan = SpineScan::run(&content, &[], true).unwrap();
        let layout = SpineLayout::OnePerVertebra {
            ext: "html".into(),
            format: "html".into(),
        };
        let spine = VirtualSpine::build(scan, root, layout).unwrap();
        let moulded = spine.mould();
        let rheo_context = spine.vertebra_injections();
        let global_context = spine.global_context(crate::reticulate::spine::FormatContext {
            target: Some("html"),
            ext: Some("html"),
            reset_footnotes: true,
            title_overrides: &HashMap::new(),
        });

        let world = RheoWorld::new_for_bundle(
            root,
            moulded.main,
            WorldSpec {
                source_overlay: Arc::new(moulded.sources),
                rheo_context: Arc::new(rheo_context),
                global_context: Some(global_context),
                format_name: Some("html".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        world
            .compile_bundle()
            .expect("(rheo-context().metadata-of)(handle) must resolve another vertebra's beacon");
    }

    /// Pins the documented gap (`docs/limitations.md`) and its gated fix in
    /// one place: a title set inside a bounded `#{ }` block leaves the
    /// beacon reporting rheo's path-derived fallback ("Bounded") on the
    /// ordinary single pass (`title-overrides` empty) — NOT `none`, since
    /// that fallback is itself the `#document(...)` wrapper's own ambient
    /// `title:` argument, ordinary Typst set-rule scoping just can't see past
    /// the block to the real one — but resolves once the caller supplies the
    /// harvested `DocumentInfo` title as an override (what
    /// `Build::compile_bundle_once`'s gated second pass does, once its own
    /// detection — a beacon-vs-`DocumentInfo` plain-text mismatch, since
    /// "missing" isn't the signal — flags this handle). Two independent
    /// bundles (rather than recompiling one), since each asserts a different
    /// expected value inline in `reader.typ`.
    #[test]
    fn metadata_two_pass_title_override_recovers_bounded_code_block_title() {
        use crate::reticulate::{SpineLayout, SpineScan, VirtualSpine};

        fn compile(
            reader_assertion: &str,
            title_overrides: &HashMap<String, String>,
        ) -> crate::Result<()> {
            let tmp = TempDir::new().unwrap();
            let root = tmp.path();
            let content = root.join("content");
            fs::create_dir_all(&content).unwrap();
            fs::write(
                content.join("bounded.typ"),
                "#{ set document(title: [Bounded Title]) }\n= Bounded\n",
            )
            .unwrap();
            fs::write(content.join("reader.typ"), reader_assertion).unwrap();

            let scan = SpineScan::run(&content, &[], true).unwrap();
            let layout = SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            };
            let spine = VirtualSpine::build(scan, root, layout).unwrap();
            let moulded = spine.mould();
            let world = RheoWorld::new_for_bundle(
                root,
                moulded.main,
                WorldSpec {
                    source_overlay: Arc::new(moulded.sources),
                    rheo_context: Arc::new(spine.vertebra_injections()),
                    global_context: Some(spine.global_context(
                        crate::reticulate::spine::FormatContext {
                            target: Some("html"),
                            ext: Some("html"),
                            reset_footnotes: true,
                            title_overrides,
                        },
                    )),
                    format_name: Some("html".to_string()),
                    ..Default::default()
                },
            )
            .unwrap();
            world.compile_bundle().map(|_| ())
        }

        // Ordinary single pass (no overrides): the beacon's own `#context`
        // read can't see the bounded block's real title, so `metadata-of`
        // reports the ambient path-derived fallback ("Bounded") instead.
        compile(
            "#context assert((rheo-context().metadata-of)(\"bounded\").at(\"title\", default: none) == [Bounded])\n= Reader\n",
            &HashMap::new(),
        )
        .expect("without title-overrides, metadata-of must still miss a bounded code block's title");

        // Gated second pass: the harvested `DocumentInfo` title fed back in as
        // an override lets the same query resolve it.
        let overrides = HashMap::from([("bounded".to_string(), "Bounded Title".to_string())]);
        compile(
            "#context assert((rheo-context().metadata-of)(\"bounded\").at(\"title\") == \"Bounded Title\")\n= Reader\n",
            &overrides,
        )
        .expect("title-overrides must let metadata-of resolve a bounded code block's title");
    }
}
