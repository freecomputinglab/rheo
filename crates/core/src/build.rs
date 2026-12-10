//! The build orchestrator.
//!
//! [`Build`] owns the full compile pipeline — format selection, smart defaults,
//! asset resolution, spine handling, and per-format compilation — independent of
//! the CLI. The `rheo` binary is a thin wrapper that maps command-line arguments
//! to [`BuildOptions`] and calls [`Build::prepare`] then [`Build::run`].

use crate::assets::AssetResolver;
use crate::buffers::Buffers;
use crate::check_session::{Baseline, CheckPath, CheckSession, Stamps};
use crate::compile::export_bundle;
use crate::config::{NarrowMode, PluginSection};
use crate::diagnostics::DiagnosticReport;
use crate::diagnostics::results::CompilationResults;
use crate::diagnostics::timing::{BuildTiming, phase};
use crate::labels::LabelIndex;
use crate::output::OutputConfig;
use crate::packages::PackageIndex;
use crate::plugins::{CastVertebra, FormatPlugin, PluginContext, TypstFormat, spine_layout_for};
use crate::project::{ProjectConfig, ProjectMode};
use crate::reticulate::bundle_source::MarrowSource;
use crate::reticulate::document_meta::DocumentMeta;
use crate::reticulate::handle::Handle;
use crate::reticulate::spine::{FormatContext, SpineLayout, SpinePrelude, SpineScan, VirtualSpine};
use crate::synth::source_injector::{InlineContext, TEMPLATE_MODULES};
use crate::transclude::{ContentTransclusion, ControlAssetKind, ControlAssets};
use crate::world::{LspPage, RheoWorld};
use crate::{RESERVED_LIGAMENT_LABEL_PREFIX, Result, RheoError};
use parking_lot::Mutex;
use std::collections::{HashMap, HashSet};
#[cfg(feature = "timings")]
use std::num::NonZeroU64;
use std::path::{Component, Path, PathBuf};
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use tracing::{debug, error, info, warn};
#[cfg(feature = "timings")]
use typst::World as _;
use typst::foundations::NativeElement as _;
use typst::introspection::Introspector as _;
use typst::model::Document as _;
use typst_kit::fonts::FontStore;

/// Inputs for preparing a [`Build`], typically mapped from CLI flags and config.
///
/// Every field defaults to "unset" — no formats requested, no directory
/// overrides, no debug artifacts — so library callers should set only what they
/// mean and spread the rest (`..BuildOptions::default()`), which keeps later
/// field additions from breaking them.
#[derive(Default)]
pub struct BuildOptions {
    /// Format names explicitly requested (e.g. from `--html`). Empty means
    /// "fall back to the config `formats` list, then to all plugins".
    pub formats: Vec<String>,
    /// Build output directory override (CLI `--build-dir`); resolved against the
    /// current working directory. `None` falls back to config, then default.
    pub build_dir: Option<PathBuf>,
    /// Additional font directories from `--font-dir`, appended on top of the
    /// autoscan/config-derived directories.
    pub font_dirs: Vec<PathBuf>,
    /// `--input KEY=VALUE` pairs, seeded onto `sys.inputs` for the Typst compile.
    /// Typst has no environment access, so this is the only way a build script can
    /// parameterise a compile. Values are strings, always. A key equal to
    /// `config::RESERVED_INPUT_KEY` (`rheo-context`) is rejected by the CLI and
    /// ignored here.
    pub inputs: HashMap<String, String>,
    /// `--emit-bundle-source`: write each plugin's synthesized bundle main to
    /// `<build_dir>/<plugin>/.rheo-bundle.typ`. A read-only debug artifact —
    /// never read back — for diagnosing marrow/spine authoring errors. Off by
    /// default.
    pub emit_bundle_source: bool,
    /// `--timings`: write Typst's own `typst-timing` trace for each compile to
    /// this path, as Chrome-tracing JSON. A read-only debug artifact for
    /// finding the dominant sub-step inside a slow compile. `None` by default.
    pub timings: Option<PathBuf>,
    /// Set by `watch` only: `timings` names a directory that gets one numbered
    /// trace per rebuild (`rebuild-000.json`, ...) rather than the single file
    /// a one-shot `rheo compile` writes. `false` for `compile`.
    pub timings_per_rebuild: bool,
    /// `--metadata-two-pass`: opt in to gated two-pass metadata resolution
    /// (see [`Build::compile_bundle_once`]) — recovers a title set inside a
    /// bounded code block for cross-vertebra reads (`metadata-of`, `@handle`)
    /// at the cost of a second bundle compile, and only when the first pass
    /// actually found such a gap. Off by default: the ordinary single-pass
    /// build never pays this cost.
    pub metadata_two_pass: bool,
    /// `--iterations`: report Typst's introspection-convergence loop as one
    /// INFO line per compile (`N convergence iteration(s) — iter(1) ...`).
    /// Enables `typst_timing` instrumentation like `timings` does, but reads
    /// the trace through a scanning `Write` that discards everything except
    /// `iter (N)` events rather than writing a trace file. `false` by default.
    pub iterations: bool,
}

/// A prepared, runnable build: a project, the selected plugins, the resolved
/// output location, and the resolved font directories.
///
/// Construct with [`Build::prepare`] (format selection + smart defaults) and
/// execute with [`Build::run`]. This is the library entry point — no CLI is
/// required to compile a project.
pub struct Build {
    project: ProjectConfig,
    plugins: Vec<Box<dyn FormatPlugin>>,
    output: OutputConfig,
    font_dirs: Vec<PathBuf>,
    /// Every diagnostic this build's compiles have reported, waiting for a
    /// caller to render (see [`Build::take_diagnostics`]). Core writes none of
    /// them anywhere itself.
    diagnostics: Mutex<DiagnosticReport>,
    /// Where this build's wall clock went, and how much output it produced.
    /// Accumulated through [`Build::timed`] and drained by
    /// [`Build::take_timing`]; a `watch` session's `Build` outlives one rebuild,
    /// so the summary is taken and reset per [`Build::run`] rather than
    /// accumulating across every rebuild of the session.
    timing: Mutex<BuildTiming>,
    /// Scanned on the first compile and shared by every plugin and pass after
    /// it: the system font scan is slow and identical across them. Lazy, so a
    /// `Build` that is only inspected (the watcher's asset spec) never pays it.
    fonts: OnceLock<Arc<FontStore>>,
    inputs: HashMap<String, String>,
    emit_bundle_source: bool,
    timings: Option<PathBuf>,
    timings_per_rebuild: bool,
    /// Assigns each rebuild's number under `timings_per_rebuild`; unused
    /// otherwise. Set by [`Build::begin_rebuild_timings`], read back by the
    /// same call's `devserver` half so the two share one number.
    rebuild_index: std::sync::atomic::AtomicUsize,
    /// This rebuild's resolved export target, stashed by
    /// [`Build::begin_rebuild_timings`] so every plugin's
    /// [`Build::compile_bundle_once`] call within it writes to the same
    /// place — the file itself for a one-shot compile, or that rebuild's
    /// numbered trace under `timings` when watching.
    current_timings_target: Mutex<Option<PathBuf>>,
    metadata_two_pass: bool,
    /// The ligaments harvested from the most recently compiled bundle (see
    /// [`Build::harvest`]) — overwritten after every compile whose pages
    /// [`Build::run`] writes, so a `watch` session's long-lived `Build` always holds the latest
    /// harvest. [`Build::narrow_one_plugin`] reads this back directly to seed
    /// and update its dependent-set chase.
    ligaments: Mutex<Ligaments>,
    /// A previous compile's harvest, set by [`Build::set_incoming_ligaments`]
    /// and fed onto `sys.inputs.rheo-ligaments` by every
    /// [`Build::compile_bundle_once`] call thereafter — the feed-back half of
    /// the mechanism [`Self::ligaments`] is the harvesting half of. `None`
    /// (the default) leaves `rheo-ligaments` absent from `sys.inputs`
    /// entirely. This only supplies the Typst-side cross-vertebra read; which
    /// vertebrae actually get recompiled is decided separately, from
    /// [`Self::ligaments`] (see [`Build::narrow_one_plugin`]). [`Build::run`]
    /// clears it, so it only lives for the narrowed rounds that set it.
    incoming_ligaments: Mutex<Option<Ligaments>>,
    /// The relative output paths the last [`Build::rebuild`] wrote when it
    /// took the narrowed path, for the watch server to drop from its
    /// in-memory `VirtualFs` so it serves them from disk instead. `None`
    /// after a full build.
    narrowed_outputs: Mutex<Option<Vec<String>>>,
    /// Content hash of each watched path's bytes as last seen in a change
    /// set, so a save that rewrites identical bytes is not rebuilt.
    seen_bytes: Mutex<HashMap<PathBuf, u64>>,
    /// Whether the last [`Build::rebuild_observed`] did nothing because every
    /// changed path was byte-identical to what it last saw.
    rebuild_skipped: std::sync::atomic::AtomicBool,
    /// Per plugin name, the relative page paths written since the last
    /// successful full [`Build::run`] (which replaces the set with its own);
    /// the next full run prunes what drops out of it. Every narrowed round
    /// adds the pages it wrote, so a page first minted by a narrowed rebuild
    /// is still pruned by the next full run once it disappears.
    written_pages: Mutex<HashMap<String, HashSet<String>>>,
    /// Per plugin name, minted page path -> the vertebra that declared it
    /// with `rheo-document(owner:)`. A full run replaces it beside
    /// `written_pages`; a narrowed rebuild prunes from it and folds its own
    /// harvest in. See [`Build::prune_narrowed`].
    mint_owners: Mutex<HashMap<String, MintOwners>>,
    /// The page paths the last narrowed [`Build::rebuild`] pruned, for the
    /// watch server to drop from its in-memory `VirtualFs`. Empty after a
    /// full build.
    narrowed_pruned: Mutex<Vec<String>>,
    /// Set once this `Build` has completed a successful [`Build::run`] —
    /// gates [`Build::rebuild`]'s narrowed-compile path: "no cached
    /// ligaments" and "first build of a session" are the same condition,
    /// since `self.ligaments` only ever holds a real harvest after a build
    /// has actually happened.
    has_built: std::sync::atomic::AtomicBool,
    /// Vertebra handles each plugin's last full compile built to disk, by plugin name;
    /// a rescanned spine with a different set stales every page's `rheo-context()`.
    spine_handles: Mutex<HashMap<String, HashSet<Handle>>>,
    /// `[watch] narrow = "auto"`'s per-session edit history.
    auto_narrow: Mutex<AutoNarrow>,
    /// Read only by the instrumentation, which is what the feature gates.
    #[cfg(feature = "timings")]
    iterations: bool,
}

/// Fraction of the spine's vertebra count beyond which a narrowed rebuild's
/// dependent set abandons the narrowed path for a full rebuild instead — see
/// [`Build::rebuild`] and [`Build::narrow_one_plugin`]. Never less than one
/// dependent.
const NARROWED_REBUILD_DEPENDENT_FRACTION: f64 = 0.25;

/// Rounds a narrowed rebuild may run before it gives up and rebuilds in full.
const NARROWED_REBUILD_MAX_ROUNDS: usize = 8;

/// Which path a [`Build::rebuild`] call took, named only for the one INFO
/// line it logs (`narrowed: ...` / `full rebuild: ...`) — an external monitor
/// greps for these two literal prefixes, so the shapes are fixed.
enum RebuildPath {
    Narrowed { rounds: usize, handles: Vec<Handle> },
    Full { reason: String },
}

impl RebuildPath {
    fn log(&self) {
        match self {
            RebuildPath::Narrowed { rounds, handles } => {
                let names = handles
                    .iter()
                    .map(Handle::to_string)
                    .collect::<Vec<_>>()
                    .join(", ");
                info!(
                    "narrowed: {} vertebra(e) in {rounds} round(s) — {names}",
                    handles.len()
                );
            }
            RebuildPath::Full { reason } => info!("full rebuild: {reason}"),
        }
    }
}

/// `[watch] narrow = "auto"`: a narrowed rebuild is only worth it when no
/// round runs with a changed ligament feed, since each such round misses
/// Typst's memo cache and costs about a full build. A changed page whose
/// attaches nobody binds narrows; one that others bind narrows only once its
/// last edit is known to have left its attaches unchanged.
#[derive(Debug, Default)]
pub(crate) struct AutoNarrow {
    last_edit_changed_attaches: HashMap<Handle, bool>,
}

impl AutoNarrow {
    /// The full-rebuild reason naming one changed page that may not narrow,
    /// or `None` when every page in `changed` may.
    pub(crate) fn blocker(&self, changed: &HashSet<Handle>, cached: &Ligaments) -> Option<String> {
        changed.iter().find_map(|h| {
            let keys = &cached.per_page.get(h)?.attaches;
            let binders = cached
                .per_page
                .iter()
                .filter(|(other, lig)| {
                    *other != h && keys.iter().any(|(k, _)| lig.binds.contains(k))
                })
                .count();
            let why = match (binders, self.last_edit_changed_attaches.get(h)) {
                (0, _) | (_, Some(false)) => return None,
                (_, Some(true)) => "its last edit changed them",
                (_, None) => "it has no edit history yet",
            };
            Some(format!(
                "auto: {h} attaches keys {binders} page(s) bind, and {why}"
            ))
        })
    }

    /// Remember, per page in `changed`, whether its attaches moved between
    /// `before` and `after` this rebuild.
    pub(crate) fn record(
        &mut self,
        changed: &HashSet<Handle>,
        before: &Ligaments,
        after: &Ligaments,
    ) {
        let attaches = |lig: &Ligaments, h| {
            lig.per_page
                .get(h)
                .map(|v| v.attaches.clone())
                .unwrap_or_default()
        };
        for h in changed {
            let diff = Build::diff_attach_keys(&attaches(before, h), &attaches(after, h));
            self.last_edit_changed_attaches
                .insert(h.clone(), !diff.is_empty());
        }
    }
}

/// Where a changed path falls, resolved by [`Build::dispatch_decision`]: a
/// spine vertebra source (narrowable), or anything else (always falls back
/// to a full rebuild).
enum RebuildDecision {
    Narrow(HashSet<Handle>),
    Full(String),
}

/// Result of [`Build::narrow_one_plugin`]'s fixpoint loop: it either settled
/// (naming every handle recompiled and every output path written, across
/// every round, and the minted pages it pruned), or a round's dependent set
/// crossed decision 6's threshold and the whole rebuild must fall back to a
/// full one instead.
enum NarrowOutcome {
    Fixpoint {
        rounds: usize,
        handles: Vec<Handle>,
        written: Vec<String>,
        pruned: Vec<String>,
    },
    ThresholdExceeded(String),
}

/// What [`Build::chase`] runs per round: compile the handles against the
/// ligament cache, returning what they harvested, or `None` if that failed.
type ChaseRound<'a> = dyn FnMut(&HashSet<Handle>, &Ligaments) -> Result<Option<Ligaments>> + 'a;

/// How [`Build::chase`] ended.
enum Chase {
    /// No round found a new dependent: the rounds run, every handle compiled
    /// in order, and the final ligament cache.
    Settled {
        rounds: usize,
        order: Vec<Handle>,
        ligaments: Ligaments,
    },
    /// A round's dependents crossed the threshold or the rounds never settled.
    Exceeded(String),
    /// A round's compile failed, leaving nothing to chase from.
    Aborted,
}

/// One narrowed compile of a check; see [`Build::check_round`].
struct CheckRound {
    report: DiagnosticReport,
    compiled: Option<(LabelIndex, Ligaments)>,
}

/// The result of [`Build::compile_spine`]: the built spine, the compiled
/// bundle's flattened files, which of those files are raw assets, the
/// optional debug bundle source, and each document's Typst-resolved metadata.
struct CompiledSpine {
    /// The built, collision-checked `VirtualSpine`.
    spine: VirtualSpine,
    /// The compiled bundle's flattened path→bytes map (documents and assets
    /// together; `assets` distinguishes them).
    files: typst_bundle::VirtualFs,
    /// Output paths in `files` that are raw assets rather than compiled documents.
    assets: HashSet<String>,
    /// The synthesized bundle main, present only when `emit_bundle_source` is set.
    bundle_source: Option<String>,
    /// Each compiled document's Typst-resolved `DocumentMeta`, keyed by the
    /// same output-path string form as `assets`.
    meta: HashMap<String, DocumentMeta>,
    /// This compile's harvest, stored by the caller only if it writes `files`.
    ligaments: Ligaments,
    /// This compile's minted-page owners, stored like `ligaments`.
    mint_owners: MintOwners,
}

/// The result of one [`Build::compile_bundle_once`] call: a single Typst
/// bundle compile, decomposed into assets/metadata/exported files, plus the
/// `bundle` itself — kept around (rather than dropped once exported) so the
/// gated second pass can query its introspector for each vertebra's own
/// beacon-reported title.
struct CompiledBundlePass {
    assets: HashSet<String>,
    meta: HashMap<String, DocumentMeta>,
    files: typst_bundle::VirtualFs,
    bundle: typst_bundle::Bundle,
}

/// One vertebra's slice of the harvested [`Ligaments`]: the (key, value)
/// pairs it attaches and the keys it binds to. A key may appear in more
/// than one vertebra's `attaches` across the whole set — that's how a
/// package expresses a one-to-many relation (tags, backlinks) — so `attaches`
/// here is this page's own contribution, not a merged view.
#[derive(Debug, Clone, Default)]
pub struct VertebraLigaments {
    /// Keys this page attaches, each paired with its opaque Typst value —
    /// rheo assigns no meaning to either; see `docs/contract.md`'s
    /// "Ligaments" section.
    pub attaches: Vec<(String, typst::foundations::Value)>,
    /// Keys this page binds to.
    pub binds: std::collections::BTreeSet<String>,
}

/// The ligaments harvested after a bundle compile (see
/// [`Build::harvest`]): for each vertebra, the keys it attaches and the
/// keys it binds to, keyed by [`Handle`]. Joining one page's `binds`
/// against another's `attaches` gives a dependency edge between them — rheo
/// only harvests the pairs, it never interprets what a key means. See
/// `docs/contract.md`'s "Ligaments" section.
#[derive(Debug, Clone, Default)]
pub struct Ligaments {
    pub per_page: HashMap<Handle, VertebraLigaments>,
}

/// Minted page path (relative, no leading `/`) -> the vertebra that declared
/// itself the page's owner with `rheo-document(owner:)`, i.e. the
/// `<rheo-mint:owner>` metadata. Only known vertebra handles are kept.
type MintOwners = HashMap<String, Handle>;

/// Label of the metadata `rheo-document(owner:)` emits inside a minted page.
const MINT_OWNER_LABEL: &str = "rheo-mint:owner";

/// The reserved prefix of every `rheo-mint:` label.
pub(crate) const MINT_LABEL_PREFIX: &str = "rheo-mint:";

/// Everything [`Build::harvest`] reads off one compiled bundle.
struct Harvest {
    ligaments: Ligaments,
    mint_owners: MintOwners,
}

impl Ligaments {
    /// Every attached key's `(page: <handle>, value: <v>)` dicts — one per
    /// attaching vertebra, since a key may be attached by several. Bound keys
    /// are NOT included; they stay Rust-side, read back from
    /// [`Build::ligaments`] to build the dependent set. Feeds
    /// `crate::keyed_store::KeyedStore` (see `docs/contract.md`'s
    /// "Ligaments" section).
    ///
    /// Values stay native, never routed through `TypstLiteral` or JSON: a
    /// waterline spike found both turn a `datetime` into its `repr()` string.
    ///
    /// Pages are visited in ascending handle order, so equal ligaments always
    /// give equal (equally hashed) output regardless of `per_page`'s
    /// `HashMap` iteration order.
    pub fn by_key(&self) -> std::collections::BTreeMap<&str, Vec<typst::foundations::Value>> {
        use typst::foundations::{Dict, Value};

        let mut pages: Vec<(&Handle, &VertebraLigaments)> = self.per_page.iter().collect();
        pages.sort_by(|(a, _), (b, _)| a.as_str().cmp(b.as_str()));

        let mut by_key: std::collections::BTreeMap<&str, Vec<Value>> = Default::default();
        for (handle, vertebra) in pages {
            for (key, value) in &vertebra.attaches {
                let mut pair = Dict::new();
                pair.insert("page".into(), Value::Str(handle.to_string().into()));
                pair.insert("value".into(), value.clone());
                by_key
                    .entry(key.as_str())
                    .or_default()
                    .push(Value::Dict(pair));
            }
        }
        by_key
    }
}

/// The result of [`Build::resolve_spine_scan`]: the merged spine config's
/// directory-scan output, the per-plugin spine layout, and the resolved
/// spine title — everything [`Build::build_virtual_spine`] needs alongside
/// the marrow gathered by [`Build::resolve_marrow`].
struct SpineScanResult {
    scan: SpineScan,
    layout: SpineLayout,
    title: Option<String>,
    /// The merged spine's `prelude` file, already read; `None` when unset.
    prelude: Option<SpinePrelude>,
}

/// The result of [`Build::resolve_marrow`]: the per-plugin output target and
/// extension, and the marrow contributions gathered for it.
struct MarrowContext {
    target: Option<&'static str>,
    ext: Option<&'static str>,
    marrow: Vec<MarrowSource>,
    marrow_prologue: Vec<MarrowSource>,
}

/// The result of [`Build::mould_bundle`]: the synthesized bundle main and
/// source overlay, the per-vertebra `rheo-context` injections, the optional
/// debug bundle source, and the resolved footnote-reset toggle — everything
/// [`Build::compile_bundle_once`] needs beyond the spine itself.
///
/// `sources`/`rheo_context` are shared rather than copied into each world: the
/// gated second pass compiles the same ones again, as does the next format.
struct MouldedBundle {
    main: String,
    /// Where every byte of `main` came from, so a diagnostic landing in
    /// authored marrow is attributed to its own file rather than to `main`.
    main_map: crate::synth::source_map::SourceMap,
    sources: Arc<HashMap<String, String>>,
    rheo_context: Arc<HashMap<String, crate::reticulate::VertebraInjection>>,
    bundle_source: Option<String>,
    reset_footnotes: bool,
}

/// [`Build::prepare_spine`]'s result: a plugin's spine, moulded and ready to
/// compile, with the format values its context carries.
struct PreparedSpine {
    virtual_spine: VirtualSpine,
    moulded: MouldedBundle,
    target: Option<&'static str>,
    ext: Option<&'static str>,
}

/// A project prepared once for a format, serving language-server page
/// syntheses; see [`Build::lsp_session`].
pub struct LspSession {
    build: Arc<Build>,
    plugin: usize,
    prepared: PreparedSpine,
    resolver: Arc<crate::packages::PackageResolver>,
}

impl LspSession {
    /// The build this session synthesizes from.
    pub fn build(&self) -> &Arc<Build> {
        &self.build
    }

    /// `path` (project-relative) synthesized as [`Build::synthesize_for_lsp`]
    /// does, with `buffers` read in place of the files they name.
    pub fn page(&self, path: &str, buffers: &Buffers) -> Result<LspPage> {
        self.world(buffers)?.lsp_page(path)
    }

    /// The project-relative path of every vertebra the bundle main includes,
    /// in spine order. A vertebra `auto_index` synthesized has no file on disk.
    pub fn pages(&self) -> impl Iterator<Item = &str> {
        self.prepared
            .virtual_spine
            .vertebrae
            .iter()
            .map(|v| v.rel_path.as_str())
    }

    /// Each vertebra's project-relative path with its canonical handle, when
    /// rheo emits that handle (not when an author's own label holds the name).
    pub fn vertebrae(&self) -> impl Iterator<Item = (&str, Option<&Handle>)> {
        self.prepared
            .virtual_spine
            .vertebrae
            .iter()
            .map(|v| (v.rel_path.as_str(), v.emit_handle.then_some(&v.handle)))
    }

    /// Lays out `dir` as a Typst package path resolving every package the way
    /// this session's builds do, for a compiler that sees only Typst's own
    /// package directories; see
    /// [`PackageResolver::link_package_path`](crate::packages::PackageResolver::link_package_path).
    pub fn link_package_path(&self, dir: &Path) -> std::io::Result<()> {
        let local = dirs::data_dir().map(|d| d.join("typst/packages"));
        self.resolver.link_package_path(dir, local.as_deref())
    }

    /// Every file the language server writes for its own compiler: rheo's
    /// template modules under [`LSP_SUPPORT_DIR`], each as a project-relative
    /// path and its inline-mode text.
    pub fn support_files(&self) -> Result<Vec<(String, String)>> {
        let world = self.world(&Buffers::default())?;
        TEMPLATE_MODULES
            .iter()
            .map(|(module, _)| InlineContext::module_path(module))
            .map(|path| Ok((path.clone(), world.lsp_page(&path)?.text)))
            .collect()
    }

    /// The bundle re-moulded with the `[spine] prelude` text `buffers` holds,
    /// when it differs from the one this session prepared with.
    fn remoulded(&self, buffers: &Buffers) -> Option<MouldedBundle> {
        let spine = &self.prepared.virtual_spine;
        let prelude = spine.vertebra_prelude.as_ref()?;
        let text = buffers.get(&self.build.project.root.join(&prelude.path))?;
        (*text != prelude.text).then(|| {
            let spine = spine.clone().with_vertebra_prelude(Some(SpinePrelude {
                path: prelude.path.clone(),
                text: text.clone(),
            }));
            self.build
                .mould_bundle(&spine, self.build.plugins[self.plugin].as_ref())
        })
    }

    fn world(&self, buffers: &Buffers) -> Result<RheoWorld> {
        let remoulded = self.remoulded(buffers);
        self.build.bundle_world(
            self.build.plugins[self.plugin].as_ref(),
            remoulded.as_ref().unwrap_or(&self.prepared.moulded),
            self.prepared.global_context(&HashMap::new()),
            &self.resolver,
            true,
            buffers,
            self.build.incoming_ligaments.lock().clone(),
        )
    }
}

impl PreparedSpine {
    /// The format-global context a compile of this spine is handed.
    fn global_context(
        &self,
        title_overrides: &HashMap<String, String>,
    ) -> crate::synth::typst_literal::TypstLiteral {
        self.virtual_spine.global_context(FormatContext {
            target: self.target,
            ext: self.ext,
            reset_footnotes: self.moulded.reset_footnotes,
            title_overrides,
        })
    }
}

/// One plugin's resolved asset context — its output directory, its config
/// section, the auto-detected package asset blocks, and its resolved assets.
///
/// The prologue that produces this is the part [`Build::run`],
/// [`Build::compile_for_watch`] and [`Build::watch_asset_spec`] share before
/// they diverge; each used to open-code it, and each handled a resolve failure
/// differently.
struct PluginAssetContext<'a> {
    output_dir: PathBuf,
    section: &'a PluginSection,
    manifest_blocks: Vec<crate::plugins::PackageAssets>,
    resolved: HashMap<&'static str, Vec<crate::plugins::Asset>>,
}

/// The result of [`Build::compile_plugin_spine`]: one plugin's resolved asset
/// context alongside its compiled spine — the "compile a spine for one
/// plugin" shape [`Build::run`] and [`Build::compile_for_watch`] share, up to
/// the point where their post-processing diverges (`run` flattens into pages
/// for the format plugin; `compile_for_watch` injects CSS/JS and
/// transclusion for the dev server's in-memory VirtualFs).
struct PluginCompile<'a> {
    ctx: PluginAssetContext<'a>,
    spine: CompiledSpine,
}

/// The result of [`Build::prepare_plugin_run`]: one plugin's compiled,
/// flattened, transclusion-resolved outputs, ready to build a
/// [`PluginContext`] and hand to [`FormatPlugin::compile`].
struct PluginRunInputs<'a> {
    output_dir: PathBuf,
    spine: VirtualSpine,
    section: &'a PluginSection,
    resolved: HashMap<&'static str, Vec<crate::plugins::Asset>>,
    manifest_blocks: Vec<crate::plugins::PackageAssets>,
    outputs: Vec<CastVertebra>,
    asset_files: Vec<(String, typst::foundations::Bytes)>,
    control: ControlAssets,
    mint_owners: MintOwners,
}

impl Build {
    /// Select formats, apply each plugin's smart defaults, and resolve the
    /// output and font directories, producing a ready-to-run [`Build`].
    ///
    /// `all_plugins` is the full set of known plugins; the build keeps only those
    /// whose names are selected by `opts.formats` (or the project config / all).
    pub fn prepare(
        mut project: ProjectConfig,
        all_plugins: Vec<Box<dyn FormatPlugin>>,
        opts: BuildOptions,
    ) -> Result<Self> {
        let formats = determine_formats(opts.formats, &project.config.formats, &all_plugins);
        let plugins = plugins_for_formats(&formats, all_plugins);

        // Apply plugin smart defaults — each plugin fills in only missing values.
        for plugin in &plugins {
            let section = project
                .config
                .plugin_sections
                .entry(plugin.name().to_string())
                .or_default();
            plugin.apply_defaults(section, &project.name);
        }

        let resolved_build_dir = resolve_build_dir(&project, opts.build_dir)?;
        let output = OutputConfig::new(&project.root, resolved_build_dir);
        let font_dirs = resolve_font_dirs(&project, &opts.font_dirs)?;
        // THE ONE MERGE SITE for the two `sys.inputs` sources, so they cannot
        // disagree about precedence. `rheo.toml [inputs]` is the BASE — a project
        // declares its defaults there and the ordinary build needs no flags — and
        // each `--input KEY=VALUE` OVERRIDES that key, because a flag is the more
        // specific statement of intent. Keys the config sets and the CLI does not
        // survive untouched, so overriding one input does not clear the rest.
        //
        // Both sources reject `config::RESERVED_INPUT_KEY` before reaching here
        // (the CLI in `parse_inputs`, the config in its `TryFrom`), and
        // `build_inputs` refuses it a third time — a library caller can construct
        // `WorldSpec` directly, so the last line of defence lives there.
        // `config::RESERVED_LIGAMENTS_INPUT_KEY` is merged and guarded the
        // same way, at all three of the same sites.
        let mut inputs = project.config.inputs.clone();
        inputs.extend(opts.inputs);

        Ok(Self {
            project,
            plugins,
            output,
            font_dirs,
            fonts: OnceLock::new(),
            diagnostics: Mutex::new(DiagnosticReport::default()),
            timing: Mutex::new(BuildTiming::default()),
            inputs,
            emit_bundle_source: opts.emit_bundle_source,
            timings: opts.timings,
            timings_per_rebuild: opts.timings_per_rebuild,
            rebuild_index: std::sync::atomic::AtomicUsize::new(0),
            current_timings_target: Mutex::new(None),
            metadata_two_pass: opts.metadata_two_pass,
            ligaments: Mutex::new(Ligaments::default()),
            incoming_ligaments: Mutex::new(None),
            narrowed_outputs: Mutex::new(None),
            seen_bytes: Mutex::new(HashMap::new()),
            rebuild_skipped: std::sync::atomic::AtomicBool::new(false),
            written_pages: Mutex::new(HashMap::new()),
            mint_owners: Mutex::new(HashMap::new()),
            narrowed_pruned: Mutex::new(Vec::new()),
            has_built: std::sync::atomic::AtomicBool::new(false),
            spine_handles: Mutex::new(HashMap::new()),
            auto_narrow: Mutex::new(AutoNarrow::default()),
            #[cfg(feature = "timings")]
            iterations: opts.iterations,
        })
    }

    /// The project being built.
    pub fn project(&self) -> &ProjectConfig {
        &self.project
    }

    /// The format plugins selected for this build.
    pub fn plugins(&self) -> &[Box<dyn FormatPlugin>] {
        &self.plugins
    }

    /// The resolved output configuration (build directory layout).
    pub fn output_config(&self) -> &OutputConfig {
        &self.output
    }

    /// Derive the set of asset sources the watcher should treat as relevant.
    ///
    /// Mirrors the asset-resolution pass in [`run`](Self::run) across every
    /// enabled plugin — collecting each resolved asset's source path, the
    /// project/plugin/package `copy` glob patterns, and the source roots of any
    /// packages that declare assets — so watch coverage is driven by what the
    /// plugins actually declare rather than a hard-coded extension list.
    ///
    /// Only packages that declare rheo assets in their `typst.toml` contribute a
    /// source root here through the per-plugin pass below, so the watched set
    /// stays tight (immutable `@preview` deps that declare nothing are never
    /// watched) — EXCEPT a `path`-backed package, added unconditionally just
    /// after: unlike a repository ref or a release, both immutable caches, its
    /// tree can change while the watch is running, so it must be covered
    /// whether or not it ships an asset block.
    pub fn watch_asset_spec(&self) -> crate::assets::watch::WatchAssetSpec {
        let default_section = PluginSection::default();
        let resolver = self.package_resolver();
        let typ_files = self
            .project
            .current_typ_files()
            .unwrap_or_else(|_| self.project.typ_files.clone());
        let packages = PackageIndex::resolved(
            &crate::packages::scan_transitive_package_imports(&typ_files, &resolver),
            &resolver,
        );

        let mut asset_paths: Vec<PathBuf> = Vec::new();
        let mut copy_globs: Vec<crate::assets::CopyGlobs> = Vec::new();
        // Canonicalized so a compiled pattern's base compares equal to the
        // (canonicalized) paths the filesystem watcher reports.
        let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let mut package_roots: Vec<PathBuf> = packages
            .source_roots()
            .filter(|(namespace, name, _)| resolver.is_path_backed(namespace, name))
            .map(|(_, _, root)| root.to_path_buf())
            .collect();

        for plugin in &self.plugins {
            // A resolve failure must not silently shrink the watched set: warn
            // and skip this plugin, so an unwatched stylesheet is at least
            // visible rather than an inexplicably dead rebuild.
            let ctx = match self.plugin_asset_context(
                plugin.as_ref(),
                &packages,
                &default_section,
                false,
            ) {
                Ok(ctx) => ctx,
                Err(e) => {
                    tracing::warn!(
                        plugin = plugin.name(),
                        error = %e,
                        "could not resolve assets; this format's assets will not be watched"
                    );
                    continue;
                }
            };

            for assets in ctx.resolved.values() {
                for asset in assets {
                    asset_paths.push(asset.source_path.clone());
                }
            }

            // Copy globs: project-level, per-package, and per-plugin asset blocks.
            if !self.project.config.copy.is_empty()
                && let Some(g) = crate::assets::CopyGlobs::compile(
                    &canon(&self.project.root),
                    &self.project.config.copy,
                )
            {
                copy_globs.push(g);
            }
            for block in &ctx.manifest_blocks {
                if !block.assets.copy.is_empty()
                    && let Some(g) = crate::assets::CopyGlobs::compile(
                        &canon(&block.source_root),
                        &block.assets.copy,
                    )
                {
                    copy_globs.push(g);
                }
                package_roots.push(block.source_root.clone());
            }
            for block in ctx.section.asset_blocks() {
                if !block.copy.is_empty()
                    && let Some(g) =
                        crate::assets::CopyGlobs::compile(&canon(&self.project.root), &block.copy)
                {
                    copy_globs.push(g);
                }
            }
        }

        crate::assets::watch::WatchAssetSpec::new(asset_paths, copy_globs, package_roots)
    }

    /// Resolve `plugin`'s output directory, config section, package asset
    /// blocks and assets. `ensure_dir` creates the output directory — the
    /// watcher-spec path only reads asset paths, so it passes `false`.
    ///
    /// Callers that go on to compile must `prewarm_and_check_versions` FIRST:
    /// pre-warming has to happen before the manifest scan below, or a package
    /// Typst would only download at compile time is invisible to it.
    /// Whether any plugin in this build leaves package auto-detection on.
    /// The package resolver for one build, built from `[packages]`.
    ///
    /// Built per build rather than cached on `Build`, so a `watch` session that
    /// keeps one `Build` alive still re-resolves a branch as it advances.
    /// Take every diagnostic this build has collected so far, leaving it empty.
    ///
    /// Warnings reach a caller no other way — only errors travel out through
    /// [`crate::RheoError`] — and rendering belongs to whoever owns the
    /// terminal, so a CLI drains this after each run and prints what it finds.
    pub fn take_diagnostics(&self) -> DiagnosticReport {
        std::mem::take(&mut self.diagnostics.lock())
    }

    /// Take this build's phase timings, leaving them empty.
    ///
    /// A `watch` session keeps one `Build` across every rebuild, so these are
    /// reset per [`Build::run`] — otherwise the summary would report the
    /// session's running total rather than the rebuild the reader just waited
    /// for.
    pub fn take_timing(&self) -> BuildTiming {
        std::mem::take(&mut self.timing.lock())
    }

    /// The ligaments harvested from the most recently compiled bundle — see
    /// [`Ligaments`]. A clone, not a drain: unlike diagnostics and timing,
    /// this is meant to still be there for the next caller to read, not
    /// consumed once.
    pub fn ligaments(&self) -> Ligaments {
        self.ligaments.lock().clone()
    }

    /// Supply a previous compile's harvest to feed onto
    /// `sys.inputs.rheo-ligaments` for every compile from here on, until the
    /// next call. Called by [`Build::compile_bundle_subset`] on each round of
    /// a narrowed rebuild, to feed back the last full harvest.
    pub fn set_incoming_ligaments(&self, ligaments: Ligaments) {
        *self.incoming_ligaments.lock() = Some(ligaments);
    }

    /// Take the relative output paths the last [`Build::rebuild`] wrote when
    /// it took the narrowed path, leaving `None`. `None` after a full build
    /// (including every fallback from a narrowed attempt).
    pub fn take_narrowed_outputs(&self) -> Option<Vec<String>> {
        self.narrowed_outputs.lock().take()
    }

    /// Whether the last [`Build::rebuild_observed`] skipped compiling because
    /// no changed path's bytes differed from the last ones it saw; the caller
    /// then has nothing to push or reload.
    pub fn rebuild_skipped(&self) -> bool {
        self.rebuild_skipped
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Drops the paths whose bytes match what was last seen for them, and
    /// records the current hash of every path that still exists. A path seen
    /// for the first time, unreadable, or deleted is kept.
    fn changed_bytes(&self, paths: &[PathBuf]) -> Vec<PathBuf> {
        use std::hash::{Hash as _, Hasher as _};
        let mut seen = self.seen_bytes.lock();
        paths
            .iter()
            .filter(|path| match std::fs::read(path) {
                Ok(bytes) => {
                    let mut hasher = std::collections::hash_map::DefaultHasher::new();
                    bytes.hash(&mut hasher);
                    seen.insert((*path).clone(), hasher.finish()) != Some(hasher.finish())
                }
                Err(_) => {
                    seen.remove(*path);
                    true
                }
            })
            .cloned()
            .collect()
    }

    /// Take the relative page paths the last narrowed [`Build::rebuild`]
    /// deleted because a recompiled vertebra stopped minting them, leaving
    /// the list empty. Always empty after a full build.
    pub fn take_narrowed_pruned(&self) -> Vec<String> {
        std::mem::take(&mut *self.narrowed_pruned.lock())
    }

    /// Run `f`, logging and accumulating how long it took under `phase`.
    ///
    /// ONE FIELD NAME AND ONE UNIT, everywhere: `phase=<name> ms=<n>`, so
    /// `RUST_LOG=rheo=debug ... | grep 'phase='` is a breakdown a reader can sum
    /// without parsing prose. `plugin` is separate rather than folded into the
    /// name because most phases run once per format and the per-format split is
    /// what tells a slow PDF from a slow HTML.
    fn timed<T>(&self, phase: &'static str, plugin: Option<&str>, f: impl FnOnce() -> T) -> T {
        let started = Instant::now();
        let out = f();
        let elapsed = started.elapsed();
        match plugin {
            Some(name) => debug!(
                phase,
                plugin = name,
                ms = elapsed.as_millis(),
                "phase complete"
            ),
            None => debug!(phase, ms = elapsed.as_millis(), "phase complete"),
        }
        self.timing.lock().record(phase, elapsed);
        out
    }

    /// This build's font store, scanned on first use and shared thereafter.
    fn fonts(&self) -> Arc<FontStore> {
        // Timed INSIDE `get_or_init`, so the phase is recorded for the one call
        // that actually scans rather than for each of the many that then find
        // the store already there.
        Arc::clone(self.fonts.get_or_init(|| {
            self.timed(phase::FONTS, None, || {
                Arc::new(crate::world::scan_fonts(&self.font_dirs))
            })
        }))
    }

    fn package_resolver(&self) -> Arc<crate::packages::PackageResolver> {
        Arc::new(crate::packages::PackageResolver::new(
            &self.project.config.packages,
        ))
    }

    /// Every package `typ_files` import, transitively, resolved (and
    /// pre-warmed when `auto_detect`), with the resolver that found them.
    fn resolve_packages(
        &self,
        typ_files: &[PathBuf],
        auto_detect: bool,
    ) -> Result<(PackageIndex, Arc<crate::packages::PackageResolver>)> {
        self.timed(phase::PACKAGES, None, || {
            let resolver = self.package_resolver();
            let package_imports =
                crate::packages::scan_transitive_package_imports(typ_files, &resolver);
            let packages = prewarm_and_resolve(&package_imports, auto_detect, &resolver)?;
            Ok((packages, resolver))
        })
    }

    fn auto_detects_packages(&self) -> bool {
        let default_section = PluginSection::default();
        self.plugins.iter().any(|plugin| {
            self.project
                .config
                .plugin_sections
                .get(plugin.name())
                .unwrap_or(&default_section)
                .auto_detect_packages
                .get()
        })
    }

    fn plugin_asset_context<'a>(
        &'a self,
        plugin: &dyn FormatPlugin,
        packages: &PackageIndex,
        default_section: &'a PluginSection,
        ensure_dir: bool,
    ) -> Result<PluginAssetContext<'a>> {
        let output_dir = self.output.dir_for_plugin(plugin.name());
        if ensure_dir {
            ensure_output_dir(&output_dir, plugin.name())?;
        }
        let section: &'a PluginSection = self
            .project
            .config
            .plugin_sections
            .get(plugin.name())
            .unwrap_or(default_section);
        let manifest_blocks = manifest_blocks_for(packages, section, plugin.name());
        let resolved = AssetResolver::new(&self.project.root, &output_dir).resolve(
            plugin,
            section,
            &manifest_blocks,
        )?;
        Ok(PluginAssetContext {
            output_dir,
            section,
            manifest_blocks,
            resolved,
        })
    }

    /// Build the virtual spine for `plugin` and compile it to an in-memory bundle.
    ///
    /// Shared by the full build and the dev-server watch path: resolves the spine
    /// options, generates the spine files for the project mode, builds and
    /// collision-checks the `VirtualSpine`, then moulds it and compiles the Typst
    /// bundle into a `VirtualFs`. Returns a [`CompiledSpine`] bundling:
    ///
    /// - `spine` / `files`: the built `VirtualSpine` and the compiled bundle's
    ///   flattened path→bytes map.
    /// - `assets`: the set of output paths that are raw *assets* rather than
    ///   compiled documents. Export flattens both kinds into one path→bytes map,
    ///   so this set is the only surviving record of which entries must bypass
    ///   the format plugin and be written verbatim.
    /// - `bundle_source`: the synthesized bundle main, present only when
    ///   `self.emit_bundle_source` is set (the caller writes it to
    ///   `.rheo-bundle.typ`; `compile_spine` has no `plugin_output_dir`).
    /// - `meta`: each compiled document's Typst-resolved `DocumentMeta`, keyed
    ///   by the same output-path string form as `assets`.
    /// - `ligaments`: the final pass's harvest, left for the caller to store.
    fn compile_spine(
        &self,
        plugin: &dyn FormatPlugin,
        plugin_section: &PluginSection,
        content_dir: &Path,
        packages: &PackageIndex,
        resolver: &Arc<crate::packages::PackageResolver>,
    ) -> Result<CompiledSpine> {
        let prepared = self.prepare_spine(
            plugin,
            plugin_section,
            content_dir,
            packages,
            &Buffers::default(),
        )?;
        let mut pass = self.compile_bundle_once(
            plugin,
            &prepared.moulded,
            prepared.global_context(&HashMap::new()),
            resolver,
        )?;

        // Gated second pass (`--metadata-two-pass`): only when opted in, and
        // only for a vertebra whose beacon actually got it wrong. A `#set
        // document(title:...)` inside a bounded code block leaves the
        // beacon's own `#context` read seeing whatever title was ambient
        // *before* the block (rheo's path-derived fallback, passed as the
        // `#document(...)` wrapper's own `title:` argument — itself a kind of
        // outer `set document(title:)` per Typst's docs on the matter) rather
        // than none, so "beacon title missing" can't be the trigger; only a
        // beacon-vs-`DocumentInfo` mismatch (both flattened to plain text,
        // side-stepping the beacon's rich-content title type) reliably
        // isolates the gap without also firing — and destructively flattening
        // rich content — for every vertebra whose beacon already resolves
        // correctly (see `docs/limitations.md`).
        if self.metadata_two_pass {
            let title_overrides =
                Self::title_overrides_for_mismatch(&prepared.virtual_spine, &pass);
            if !title_overrides.is_empty() {
                pass = self.compile_bundle_once(
                    plugin,
                    &prepared.moulded,
                    prepared.global_context(&title_overrides),
                    resolver,
                )?;
            }
        }

        // Harvested from whichever pass is final (the gated second pass, when
        // it ran). See `Ligaments`.
        let PreparedSpine {
            virtual_spine,
            moulded,
            ..
        } = prepared;
        let known_handles: HashSet<Handle> = virtual_spine
            .vertebrae
            .iter()
            .map(|v| v.handle.clone())
            .collect();
        let Harvest {
            ligaments,
            mint_owners,
        } = Self::harvest(&pass.bundle, &known_handles);

        Ok(CompiledSpine {
            spine: virtual_spine,
            files: pass.files,
            assets: pass.assets,
            bundle_source: moulded.bundle_source,
            meta: pass.meta,
            ligaments,
            mint_owners,
        })
    }

    /// `path` as a language server hands it to its own Typst compiler under
    /// `format`: synthesized as a build would, but with rheo's context written
    /// into the text rather than read off `sys.inputs`. `path` is
    /// project-relative; the bundle main is `rheo_spine.typ`. Single-pass, so
    /// the context never carries title overrides. `buffers` are read in place
    /// of the files they name.
    pub fn synthesize_for_lsp(
        self: &Arc<Self>,
        format: &str,
        path: &str,
        buffers: &Buffers,
    ) -> Result<LspPage> {
        self.lsp_session(format, buffers)?.page(path, buffers)
    }

    /// The project prepared once for `format` — packages, spine, marrow,
    /// mould, global context — so many pages can be synthesized cheaply. It
    /// shares the build, so it outlives the caller's handle; `buffers` are read for the prelude
    /// and marrow only, so a change to those, to `rheo.toml`, or to the set
    /// of pages needs a new session.
    pub fn lsp_session(self: &Arc<Self>, format: &str, buffers: &Buffers) -> Result<LspSession> {
        let plugin = self
            .plugins
            .iter()
            .position(|p| p.name() == format)
            .ok_or_else(|| {
                RheoError::project_config(format!("format {format} is not selected for this build"))
            })?;
        let (prepared, resolver) = self.prepare_plugin(self.plugins[plugin].as_ref(), buffers)?;
        Ok(LspSession {
            build: Arc::clone(self),
            plugin,
            prepared,
            resolver,
        })
    }

    /// Every diagnostic and label a compile of the project reports, with
    /// `buffers` read in place of the files they name; a compile that fails
    /// has no labels. Compiles one format (HTML when selected, else the
    /// first) in full and writes nothing.
    pub fn check(&self, buffers: &Buffers) -> Result<(DiagnosticReport, LabelIndex)> {
        self.check_in(&mut CheckSession::default(), buffers)
    }

    /// [`Build::check`], recompiling only the pages `buffers` and the files on
    /// disk changed since `session`'s last check, plus their ligament
    /// dependents, the way a `watch` rebuild narrows; the rest of the result
    /// is the last check's. Compiles in full when there is no previous
    /// check, when narrowing is off, or when the change reaches more than
    /// pages (`rheo.toml`, the prelude, marrow, the set of pages).
    pub fn check_in(
        &self,
        session: &mut CheckSession,
        buffers: &Buffers,
    ) -> Result<(DiagnosticReport, LabelIndex)> {
        let plugin = self
            .plugins
            .iter()
            .find(|p| p.name() == "html")
            .or_else(|| self.plugins.first())
            .ok_or_else(|| RheoError::project_config("no format is selected for this build"))?;
        let plugin = plugin.as_ref();
        let stamps = Stamps::of(
            self.project
                .current_typ_files()?
                .into_iter()
                .chain(self.project.config_path.clone()),
        );
        let (prepared, resolver) = self.prepare_plugin(plugin, buffers)?;
        let content_dir = resolve_effective_content_dir(&self.project);
        let content_dir = content_dir
            .strip_prefix(&self.project.root)
            .unwrap_or(&content_dir);

        if let Some(done) = self.check_narrowed(
            plugin,
            session,
            &prepared.virtual_spine,
            &resolver,
            (buffers, stamps.clone()),
        )? {
            return Ok(done);
        }

        let world = self.bundle_world(
            plugin,
            &prepared.moulded,
            prepared.global_context(&HashMap::new()),
            &resolver,
            false,
            buffers,
            None,
        )?;
        let spine = &prepared.virtual_spine;
        let handles: HashSet<Handle> = spine.vertebrae.iter().map(|v| v.handle.clone()).collect();
        // A failed compile's errors are already in the world's report.
        let compiled = self
            .timed(phase::TYPST_COMPILE, Some(plugin.name()), || {
                world.compile_bundle()
            })
            .ok()
            .map(|bundle| {
                let labels =
                    LabelIndex::from_bundle(&bundle, &world, &spine.vertebrae, content_dir);
                (labels, Self::harvest(&bundle, &handles).ligaments)
            });
        let report = world.take_diagnostics();
        let labels = compiled.as_ref().map(|(labels, _)| labels.clone());
        session.baseline = compiled.map(|(labels, ligaments)| Baseline {
            buffers: buffers.clone(),
            stamps,
            handles,
            ligaments,
            labels,
            report: report.clone(),
        });
        Ok((report, labels.unwrap_or_default()))
    }

    /// [`Build::check_in`]'s narrowed path: `None` when it declines, naming
    /// why in `session`.
    fn check_narrowed(
        &self,
        plugin: &dyn FormatPlugin,
        session: &mut CheckSession,
        spine: &VirtualSpine,
        resolver: &Arc<crate::packages::PackageResolver>,
        (buffers, stamps): (&Buffers, Stamps),
    ) -> Result<Option<(DiagnosticReport, LabelIndex)>> {
        let mut decline = |reason: &str| {
            debug!(reason, "checking the whole project");
            session.last = CheckPath::Full(reason.to_string());
            Ok(None)
        };
        let Some(mut base) = session.baseline.take() else {
            return decline("no previous check to narrow from");
        };
        if plugin.assembles_whole_spine() {
            return decline("the format assembles the whole spine into one file");
        }
        let handles: HashSet<Handle> = spine.vertebrae.iter().map(|v| v.handle.clone()).collect();
        if handles != base.handles {
            return decline("the set of pages changed");
        }
        let changed_files = base.changed_files(buffers, &stamps);
        if changed_files.is_empty() {
            base.buffers = buffers.clone();
            base.stamps = stamps;
            let done = (base.report.clone(), base.labels.clone());
            session.baseline = Some(base);
            session.last = CheckPath::Unchanged;
            return Ok(Some(done));
        }
        let changed = match Self::dispatch_decision(
            spine,
            &changed_files,
            &self.project.root,
            true,
            self.project.config.narrowed_rebuilds_enabled(),
        ) {
            RebuildDecision::Narrow(changed) => changed,
            RebuildDecision::Full(reason) => return decline(&reason),
        };
        if self.project.config.narrow_mode() == NarrowMode::Auto
            && let Some(reason) = session.auto.blocker(&changed, &base.ligaments)
        {
            return decline(&reason);
        }

        let (mut report, mut labels) = (base.report.clone(), base.labels.clone());
        let files = |handles: &HashSet<Handle>| -> HashSet<String> {
            spine
                .vertebrae
                .iter()
                .filter(|v| handles.contains(&v.handle))
                .map(|v| v.rel_path.clone())
                .collect()
        };
        let chased = self.chase(
            spine.vertebrae.len(),
            &changed,
            base.ligaments.clone(),
            &mut |round, cached| {
                let fresh = self.check_round(plugin, spine, round, cached, resolver, buffers)?;
                let files = files(round);
                report = report.replaced_by(fresh.report, &files);
                Ok(fresh.compiled.map(|(round_labels, ligaments)| {
                    labels = labels.replaced_by(round_labels, round, &files);
                    ligaments
                }))
            },
            &mut |_| {},
        )?;
        let (path, ligaments) = match chased {
            Chase::Exceeded(reason) => return decline(&reason),
            Chase::Settled {
                rounds,
                order,
                ligaments,
            } => {
                session.auto.record(&changed, &base.ligaments, &ligaments);
                (
                    CheckPath::Narrowed {
                        rounds,
                        handles: order,
                    },
                    ligaments,
                )
            }
            Chase::Aborted => (
                CheckPath::Narrowed {
                    rounds: 1,
                    handles: changed.iter().cloned().collect(),
                },
                base.ligaments,
            ),
        };
        let done = (
            report.clone(),
            if report.has_errors() {
                LabelIndex::default()
            } else {
                labels.clone()
            },
        );
        session.baseline = Some(Baseline {
            buffers: buffers.clone(),
            stamps,
            handles,
            ligaments,
            labels,
            report,
        });
        session.last = path;
        Ok(Some(done))
    }

    /// One compile of only `subset`, for a check: its diagnostics, and when
    /// it succeeded its labels and harvested ligaments.
    fn check_round(
        &self,
        plugin: &dyn FormatPlugin,
        spine: &VirtualSpine,
        subset: &HashSet<Handle>,
        cached: &Ligaments,
        resolver: &Arc<crate::packages::PackageResolver>,
        buffers: &Buffers,
    ) -> Result<CheckRound> {
        let (moulded, context) = self.subset_inputs(plugin, spine, subset);
        let world = self.bundle_world(
            plugin,
            &moulded,
            context,
            resolver,
            false,
            buffers,
            Some(cached.clone()),
        )?;
        let content_dir = resolve_effective_content_dir(&self.project);
        let content_dir = content_dir
            .strip_prefix(&self.project.root)
            .unwrap_or(&content_dir);
        let known: HashSet<Handle> = spine.vertebrae.iter().map(|v| v.handle.clone()).collect();
        let compiled = self
            .timed(phase::TYPST_COMPILE, Some(plugin.name()), || {
                world.compile_bundle()
            })
            .ok()
            .map(|bundle| {
                (
                    LabelIndex::from_bundle(&bundle, &world, &spine.vertebrae, content_dir),
                    Self::harvest(&bundle, &known).ligaments,
                )
            });
        Ok(CheckRound {
            report: world.take_diagnostics(),
            compiled,
        })
    }

    /// Packages and the prepared single-pass spine for `plugin`: everything
    /// short of building a world.
    fn prepare_plugin(
        &self,
        plugin: &dyn FormatPlugin,
        buffers: &Buffers,
    ) -> Result<(PreparedSpine, Arc<crate::packages::PackageResolver>)> {
        let default_section = PluginSection::default();
        let plugin_section = self
            .project
            .config
            .plugin_sections
            .get(plugin.name())
            .unwrap_or(&default_section);
        let typ_files = self.project.current_typ_files()?;
        let (packages, resolver) =
            self.resolve_packages(&typ_files, plugin_section.auto_detect_packages.get())?;
        let content_dir = resolve_effective_content_dir(&self.project);
        let prepared =
            self.prepare_spine(plugin, plugin_section, &content_dir, &packages, buffers)?;
        Ok((prepared, resolver))
    }

    /// Scan, assemble and mould `plugin`'s spine: everything short of
    /// compiling it.
    fn prepare_spine(
        &self,
        plugin: &dyn FormatPlugin,
        plugin_section: &PluginSection,
        content_dir: &Path,
        packages: &PackageIndex,
        buffers: &Buffers,
    ) -> Result<PreparedSpine> {
        let scan = self.timed(phase::SPINE_SCAN, Some(plugin.name()), || {
            self.resolve_spine_scan(plugin, plugin_section, content_dir, buffers)
        })?;
        let marrow_ctx = self.timed(phase::MARROW, Some(plugin.name()), || {
            self.resolve_marrow(plugin, plugin_section, content_dir, packages, buffers)
        })?;

        let virtual_spine =
            self.build_virtual_spine(scan, marrow_ctx.marrow, marrow_ctx.marrow_prologue, buffers)?;

        let moulded = self.timed(phase::MOULD, Some(plugin.name()), || {
            self.mould_bundle(&virtual_spine, plugin)
        });
        Ok(PreparedSpine {
            virtual_spine,
            moulded,
            target: marrow_ctx.target,
            ext: marrow_ctx.ext,
        })
    }

    /// Merge the spine config and scan `content_dir` for `plugin`'s spine —
    /// the base spine (directory scan, or a one-node flat spine for a
    /// single-file project), customized by the three config knobs (exclude,
    /// then section layering, then flat reorder).
    fn resolve_spine_scan(
        &self,
        plugin: &dyn FormatPlugin,
        plugin_section: &PluginSection,
        content_dir: &Path,
        buffers: &Buffers,
    ) -> Result<SpineScanResult> {
        let spine = crate::config::Spine::merged_over(
            plugin_section.spine.as_ref(),
            self.project.config.spine.as_ref(),
        );

        let layout = spine_layout_for(
            plugin.spine_layout_kind(),
            plugin,
            &self.project.name,
            spine.title.as_deref(),
        );

        let scan = match self.project.mode {
            ProjectMode::SingleFile => {
                SpineScan::flat(&[self.project.typ_files[0].clone()], content_dir)
            }
            ProjectMode::Directory => SpineScan::run_with_marrow(
                content_dir,
                &spine.exclude,
                self.project.config.marrow_file(),
                spine.auto_index,
                spine.prelude.as_deref(),
            )?
            .apply_layering(content_dir, spine.layering.as_ref())?,
        };

        debug!(
            plugin = plugin.name(),
            files = scan.files.len(),
            "building virtual spine"
        );

        // Unreadable is fatal, unlike a missing marrow file: marrow's filename
        // has a default, so absence means "ships none", where this key exists
        // only because someone wrote a path.
        let prelude = match &spine.prelude {
            None => None,
            Some(rel) => {
                let path = content_dir.join(rel);
                let text = buffers.read_to_string(&path).map_err(|e| {
                    RheoError::io(e, format!("reading spine prelude '{}'", path.display()))
                })?;
                // The project-relative display path — what every other
                // diagnostic names a file by (see `RheoWorld`'s `Files::name`).
                let display_path = pathdiff::diff_paths(&path, &self.project.root)
                    .unwrap_or_else(|| path.clone())
                    .to_string_lossy()
                    .into_owned();
                Some(SpinePrelude {
                    path: display_path,
                    text,
                })
            }
        };

        Ok(SpineScanResult {
            scan,
            layout,
            title: spine.title,
            prelude,
        })
    }

    /// Resolve the per-plugin rheo target/extension and gather marrow for it.
    ///
    /// `ext` rides on rheo-context alongside `target` (present for per-page
    /// plugin formats, omitted for the combined PDF) so typ/rheo.typ can build
    /// cross-vertebra hrefs without hardcoding the extension.
    ///
    /// Marrow only makes sense for per-page targets: `document()` and
    /// `asset()` both hard-error under the combined PDF target ("setting the
    /// document format is only supported in the bundle target"), so the same
    /// `ext` gate that marks a per-page format decides whether to gather it at
    /// all. Position (prologue, spliced before every document, vs. epilogue,
    /// spliced after) is per-contribution: a package picks its own by
    /// filename (`.marrow.prologue.typ` vs `.marrow.typ`); the project picks
    /// its own via `rheo.toml`'s `[marrow] position` key, defaulting to
    /// epilogue so an unconfigured project compiles byte-identically. Within
    /// each position, packages contribute first in import order, then the
    /// project's own file, so it can build on what they registered.
    fn resolve_marrow(
        &self,
        plugin: &dyn FormatPlugin,
        plugin_section: &PluginSection,
        content_dir: &Path,
        packages: &PackageIndex,
        buffers: &Buffers,
    ) -> Result<MarrowContext> {
        let target = plugin.rheo_target();
        let ext = target.map(|_| plugin.extension());

        let mut marrow = Vec::new();
        let mut marrow_prologue = Vec::new();
        if ext.is_some() {
            // Behind the same opt-out that governs every other package-driven
            // behaviour.
            if plugin_section.auto_detect_packages.get() {
                // The index this build already resolved (through the resolver,
                // not a directory probe: a package from a repository ref lives
                // at a sha-keyed path no probe matches, so probing finds no
                // `.marrow.typ` and the package mints none of the pages it
                // exists to mint — silently, on a green build).
                marrow.extend(packages.marrow());
                marrow_prologue.extend(packages.marrow_prologue());
            }

            // The explicit names first; a bare `.marrow.typ` is read only when
            // neither is present, and then takes the position the flag names.
            let mut explicit = false;
            for (name, into) in [
                (crate::MARROW_PROLOGUE_FILE, &mut marrow_prologue),
                (crate::MARROW_EPILOGUE_FILE, &mut marrow),
            ] {
                if let Some(source) =
                    read_marrow_at(&self.project.root, &content_dir.join(name), buffers)?
                {
                    into.push(source);
                    explicit = true;
                }
            }
            if !explicit {
                let bare = content_dir.join(self.project.config.marrow_file());
                if let Some(source) = read_marrow_at(&self.project.root, &bare, buffers)? {
                    match self.project.config.marrow_is_epilogue() {
                        true => marrow.push(source),
                        false => marrow_prologue.push(source),
                    }
                }
            }
        }

        Ok(MarrowContext {
            target,
            ext,
            marrow,
            marrow_prologue,
        })
    }

    /// Build and collision-check the `VirtualSpine` from a resolved scan
    /// and marrow.
    fn build_virtual_spine(
        &self,
        SpineScanResult {
            scan,
            layout,
            title,
            prelude,
        }: SpineScanResult,
        marrow: Vec<MarrowSource>,
        marrow_prologue: Vec<MarrowSource>,
        buffers: &Buffers,
    ) -> Result<VirtualSpine> {
        let virtual_spine = VirtualSpine::build_with(scan, &self.project.root, layout, buffers)?
            .with_title(title)
            .with_vertebra_prelude(prelude)
            .with_marrow(marrow)
            .with_marrow_prologue(marrow_prologue);
        virtual_spine.check_output_collisions()?;
        Ok(virtual_spine)
    }

    /// Mould the spine into a bundle main + source overlay, and resolve the
    /// per-vertebra injections, debug source, and footnote-reset toggle that
    /// ride alongside it into [`Build::compile_bundle_once`].
    fn mould_bundle(
        &self,
        virtual_spine: &VirtualSpine,
        plugin: &dyn FormatPlugin,
    ) -> MouldedBundle {
        let moulded = virtual_spine.mould();
        let bundle_source = self.emit_bundle_source.then(|| moulded.main.clone());
        let rheo_context = virtual_spine.vertebra_injections();
        // Per-format footnote-reset toggle (default true); only takes effect for
        // per-page formats, since rheo.typ ANDs it with the `ext` gate.
        let reset_footnotes = self
            .project
            .config
            .plugin_section(plugin.name())
            .reset_footnotes
            .get();

        MouldedBundle {
            main: moulded.main,
            main_map: moulded.main_map,
            sources: Arc::new(moulded.sources),
            rheo_context: Arc::new(rheo_context),
            bundle_source,
            reset_footnotes,
        }
    }

    /// Vertebrae whose beacon-reported title disagrees with the
    /// Typst-resolved `DocumentMeta` title from `pass` — the gap
    /// `compile_spine`'s gated second pass exists to close.
    fn title_overrides_for_mismatch(
        virtual_spine: &VirtualSpine,
        pass: &CompiledBundlePass,
    ) -> HashMap<String, String> {
        virtual_spine
            .vertebrae
            .iter()
            .filter_map(|v| {
                let resolved = pass
                    .meta
                    .get(&v.output_path)
                    .and_then(DocumentMeta::title)?;
                let beacon = Self::beacon_title_plain_text(&pass.bundle, &v.handle);
                (beacon.as_deref() != Some(resolved))
                    .then(|| (v.handle.to_string(), resolved.to_string()))
            })
            .collect()
    }

    /// The world `plugin` compiles `moulded` in, its context seeded onto
    /// `sys.inputs` or, with `inline_context`, written into the served text.
    #[allow(clippy::too_many_arguments)]
    fn bundle_world(
        &self,
        plugin: &dyn FormatPlugin,
        moulded: &MouldedBundle,
        global_context: crate::synth::typst_literal::TypstLiteral,
        resolver: &Arc<crate::packages::PackageResolver>,
        inline_context: bool,
        buffers: &Buffers,
        ligaments: Option<Ligaments>,
    ) -> Result<RheoWorld> {
        RheoWorld::new_for_bundle(
            &self.project.root,
            moulded.main.clone(),
            crate::world::WorldSpec {
                source_overlay: Arc::clone(&moulded.sources),
                rheo_context: Arc::clone(&moulded.rheo_context),
                virtual_main_map: moulded.main_map.clone(),
                global_context: Some(global_context),
                format_name: plugin.rheo_target().map(str::to_string),
                fonts: Some(self.fonts()),
                user_inputs: self.inputs.clone(),
                packages: Some(Arc::clone(resolver)),
                ligaments,
                image_assets: plugin.name() == "html"
                    && self
                        .project
                        .config
                        .plugin_section(plugin.name())
                        .image_assets
                        .get(),
                inline_context,
                buffers: buffers.relative_to(&self.project.root),
                ..Default::default()
            },
        )
    }

    /// Compile the moulded bundle main once — the shared step behind both the
    /// ordinary single pass and the gated second pass of `compile_spine`.
    fn compile_bundle_once(
        &self,
        plugin: &dyn FormatPlugin,
        moulded: &MouldedBundle,
        global_context: crate::synth::typst_literal::TypstLiteral,
        resolver: &Arc<crate::packages::PackageResolver>,
    ) -> Result<CompiledBundlePass> {
        let world = self.bundle_world(
            plugin,
            moulded,
            global_context,
            resolver,
            false,
            &Buffers::default(),
            self.incoming_ligaments.lock().clone(),
        )?;
        self.enable_typst_instrumentation();
        // Drained whether or not the compile succeeded: a failed pass's
        // diagnostics are exactly the ones worth rendering.
        let compiled = self.timed(phase::TYPST_COMPILE, Some(plugin.name()), || {
            world.compile_bundle()
        });
        self.diagnostics.lock().extend(world.take_diagnostics());
        self.report_typst_instrumentation(&world);
        let bundle = compiled?;
        let mut assets: HashSet<String> = HashSet::new();
        let mut meta: HashMap<String, DocumentMeta> = HashMap::new();
        for (path, file) in bundle.files.iter() {
            let output_path = path.get_with_slash().trim_start_matches('/').to_string();
            match file {
                typst_bundle::BundleFile::Asset(_) => {
                    assets.insert(output_path);
                }
                typst_bundle::BundleFile::Document(doc) => {
                    meta.insert(output_path, DocumentMeta::new(doc.info().clone()));
                }
            }
        }
        let files = self.timed(phase::EXPORT, Some(plugin.name()), || {
            export_bundle(&bundle)
        })?;
        Ok(CompiledBundlePass {
            assets,
            meta,
            files,
            bundle,
        })
    }

    /// Resolve and stash this rebuild's timings export target, before its
    /// plugins compile, so every [`Build::compile_bundle_once`] call within
    /// the same rebuild writes to the same place.
    ///
    /// A one-shot `rheo compile` (`timings_per_rebuild` false) writes straight
    /// to `self.timings`, unchanged from before this existed. A `watch`
    /// session treats `self.timings` as a directory and numbers a trace per
    /// rebuild — `rebuild-000.json`, `rebuild-001.json`, ... — assigning the
    /// next number from `rebuild_index` on the ordinary [`Build::run`] half of
    /// a rebuild (`devserver` false) and reusing that same number, suffixed,
    /// for the `--open` dev-server's extra [`Build::compile_for_watch`] half
    /// (`devserver` true) — the two are one rebuild, not two.
    fn begin_rebuild_timings(&self, devserver: bool) {
        let Some(dir_or_file) = &self.timings else {
            *self.current_timings_target.lock() = None;
            return;
        };
        let target = if self.timings_per_rebuild {
            use std::sync::atomic::Ordering;
            let idx = if devserver {
                self.rebuild_index.load(Ordering::Relaxed).saturating_sub(1)
            } else {
                self.rebuild_index.fetch_add(1, Ordering::Relaxed)
            };
            if let Err(e) = std::fs::create_dir_all(dir_or_file) {
                warn!(path = %dir_or_file.display(), error = %e, "failed to create timings trace directory");
            }
            dir_or_file.join(rebuild_trace_filename(idx, devserver))
        } else {
            dir_or_file.clone()
        };
        *self.current_timings_target.lock() = Some(target);
    }

    /// Turn Typst's own instrumentation on, if anything is going to read it.
    /// `typst_timing::enable()` is process-global and idempotent.
    #[cfg(feature = "timings")]
    fn enable_typst_instrumentation(&self) {
        if self.timings.is_some() || self.iterations {
            typst_timing::enable();
        }
    }

    /// Read whatever Typst's instrumentation recorded during the compile that
    /// just finished: a trace file, a convergence summary, or both.
    ///
    /// `typst_timing::export_json` clears the event buffer, so there is at
    /// most ONE export per compile — which is why `--iterations` writes the
    /// `--timings` file itself when both are given, rather than each flag
    /// exporting for itself.
    #[cfg(feature = "timings")]
    fn report_typst_instrumentation(&self, world: &RheoWorld) {
        let target = self.current_timings_target.lock().clone();
        if self.iterations {
            Self::report_convergence(world, target.as_deref());
        } else if let Some(path) = target {
            Self::export_timings(world, &path);
        }
    }

    /// Both halves above, in a build with the `timings` feature compiled out.
    /// Nothing can ask for instrumentation — the flags that would are not
    /// registered — so there is nothing to enable and nothing to read.
    #[cfg(not(feature = "timings"))]
    fn enable_typst_instrumentation(&self) {}

    #[cfg(not(feature = "timings"))]
    fn report_typst_instrumentation(&self, _world: &RheoWorld) {}

    /// Write the `typst-timing` trace recorded during the just-finished
    /// compile to `path`, as Chrome-tracing JSON. A failure to create or
    /// write the file is a warning, not a build error — this is a debug
    /// artifact, and a build that succeeds except for its instrumentation has
    /// succeeded.
    #[cfg(feature = "timings")]
    fn export_timings(world: &RheoWorld, path: &Path) {
        let file = match std::fs::File::create(path) {
            Ok(file) => file,
            Err(e) => {
                warn!(path = %path.display(), error = %e, "failed to create timings trace file");
                return;
            }
        };
        let writer = std::io::BufWriter::new(file);
        if let Err(e) = typst_timing::export_json(writer, |raw| {
            resolve_timing_span(world, raw).unwrap_or_else(|| ("unknown".to_string(), 0))
        }) {
            warn!(path = %path.display(), error = %e, "failed to write timings trace");
        }
    }

    /// Report the just-finished compile's introspection-convergence
    /// iterations as one INFO line — see [`crate::diagnostics::convergence`].
    /// Reads the `typst_timing` trace through a scanning `Write` that never
    /// materializes it; `timings_target`, when set, tees the same pass to
    /// that file, since `export_json` can only be called once per compile.
    /// The serialization cost through `export_json` is unavoidable and
    /// proportional to project size, not something the scanner can optimize.
    /// Prints nothing when the compile recorded no `iter (N)` events, which
    /// only happens if instrumentation wasn't actually enabled.
    #[cfg(feature = "timings")]
    fn report_convergence(world: &RheoWorld, timings_target: Option<&Path>) {
        use crate::diagnostics::convergence::ConvergenceScanner;

        let tee = timings_target.and_then(|path| match std::fs::File::create(path) {
            Ok(file) => Some(Box::new(std::io::BufWriter::new(file)) as Box<dyn std::io::Write>),
            Err(e) => {
                warn!(path = %path.display(), error = %e, "failed to create timings trace file");
                None
            }
        });
        // Resolving a span to a file and a line is a lookup per event, and
        // there are millions of them. Worth paying only when a trace file is
        // actually being written: the scanner discards every byte of the
        // `args` object those locations land in.
        let teeing = tee.is_some();
        let mut scanner = match tee {
            Some(tee) => ConvergenceScanner::with_tee(tee),
            None => ConvergenceScanner::new(),
        };
        let export = typst_timing::export_json(&mut scanner, |raw| match teeing {
            true => resolve_timing_span(world, raw).unwrap_or_else(|| ("unknown".to_string(), 0)),
            false => (String::new(), 0),
        });
        if let Err(e) = export {
            warn!(error = %e, "failed to scan convergence-iteration timings");
            return;
        }
        if let Some(line) = scanner.finish() {
            info!("{line}");
        }
    }

    /// The plain-text `title` a vertebra's own metadata beacon (`<rheo-meta:
    /// handle>`) reports, read directly off the compiled bundle's
    /// introspector rather than through a live Typst `#context` query.
    /// `None` when there's no beacon, no `title` field, or it's `none`.
    fn beacon_title_plain_text(
        bundle: &typst_bundle::Bundle,
        handle: &Handle,
    ) -> Option<ecow::EcoString> {
        let label =
            typst::foundations::Label::new(typst::utils::PicoStr::intern(&handle.meta_label()))?;
        let found = bundle
            .introspector
            .query(&typst::foundations::Selector::Label(label));
        let elem = found
            .first()?
            .to_packed::<typst::introspection::MetadataElem>()?;
        let typst::foundations::Value::Dict(dict) = &elem.value else {
            return None;
        };
        match dict.get("title").ok()? {
            typst::foundations::Value::Content(c) => Some(c.plain_text()),
            _ => None,
        }
    }

    /// Harvest the ligaments from a just-compiled bundle: every
    /// `#metadata(..)` element labelled `<rheo-ligament:attach>` or
    /// `<rheo-ligament:bind>` (emitted by a package's
    /// `rheo-ligament-attach`/`rheo-ligament-bind` calls, `crates/core/src/typ/rheo.typ`),
    /// grouped per page. One query across every metadata element
    /// (`Selector::Elem(MetadataElem::ELEM, None)`) rather than one query
    /// per key, since the set of keys a package mints is open-ended and not
    /// knowable ahead of the query — unlike [`Self::beacon_title_plain_text`],
    /// which queries one known label.
    ///
    /// A node is dropped — never a hard error — when its label isn't one of
    /// the two reserved shapes, its value isn't a dict, its `page`/`key`
    /// field is missing or non-string, or `page` doesn't name a vertebra in
    /// `known_handles`. One warning covers the whole harvest when anything
    /// was dropped; this never logs per node.
    ///
    /// The same pass collects the `<rheo-mint:owner>` metadata
    /// `rheo-document(owner:)` emits into [`Harvest::mint_owners`]: page path
    /// (leading `/` trimmed) -> owner. A node whose `path`/`owner` is not a
    /// string, or whose owner is not in `known_handles`, is skipped, which
    /// leaves that page unowned — never pruned by a narrowed rebuild.
    fn harvest(bundle: &typst_bundle::Bundle, known_handles: &HashSet<Handle>) -> Harvest {
        let found = bundle
            .introspector
            .query(&typst::foundations::Selector::Elem(
                typst::introspection::MetadataElem::ELEM,
                None,
            ));

        let attach_label = format!("{RESERVED_LIGAMENT_LABEL_PREFIX}attach");
        let bind_label = format!("{RESERVED_LIGAMENT_LABEL_PREFIX}bind");
        let mut per_page: HashMap<Handle, VertebraLigaments> = HashMap::new();
        let mut mint_owners = MintOwners::new();
        let mut dropped = 0usize;

        for content in found.iter() {
            let Some(packed) = content.to_packed::<typst::introspection::MetadataElem>() else {
                continue;
            };
            let is_attach = match packed.label() {
                Some(label) if *label.resolve() == *attach_label => true,
                Some(label) if *label.resolve() == *bind_label => false,
                Some(label) if *label.resolve() == *MINT_OWNER_LABEL => {
                    if let typst::foundations::Value::Dict(dict) = &packed.value
                        && let Ok(typst::foundations::Value::Str(path)) = dict.get("path")
                        && let Ok(typst::foundations::Value::Str(owner)) = dict.get("owner")
                    {
                        let owner = Handle::new(owner.as_str().to_string());
                        if known_handles.contains(&owner) {
                            mint_owners
                                .insert(path.as_str().trim_start_matches('/').to_string(), owner);
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            let typst::foundations::Value::Dict(dict) = &packed.value else {
                dropped += 1;
                continue;
            };
            let page = match dict.get("page") {
                Ok(typst::foundations::Value::Str(s)) => s.as_str().to_string(),
                _ => {
                    dropped += 1;
                    continue;
                }
            };
            let handle = Handle::new(page);
            if !known_handles.contains(&handle) {
                dropped += 1;
                continue;
            }
            let key = match dict.get("key") {
                Ok(typst::foundations::Value::Str(s)) => s.as_str().to_string(),
                _ => {
                    dropped += 1;
                    continue;
                }
            };

            let entry = per_page.entry(handle).or_default();
            if is_attach {
                let value = dict
                    .get("value")
                    .ok()
                    .cloned()
                    .unwrap_or(typst::foundations::Value::None);
                entry.attaches.push((key, value));
            } else {
                entry.binds.insert(key);
            }
        }

        if dropped > 0 {
            warn!(dropped, "ligaments harvest dropped malformed node(s)");
        }

        Harvest {
            ligaments: Ligaments { per_page },
            mint_owners,
        }
    }

    /// Resolve `plugin`'s asset context and compile its spine — the "compile
    /// a spine for one plugin" shape shared by [`Build::run`] (via
    /// [`Build::prepare_plugin_run`]) and [`Build::compile_for_watch`], up to
    /// the point where their post-processing diverges.
    fn compile_plugin_spine<'a>(
        &'a self,
        plugin: &dyn FormatPlugin,
        packages: &PackageIndex,
        default_section: &'a PluginSection,
        content_dir: &Path,
        package_resolver: &Arc<crate::packages::PackageResolver>,
    ) -> Result<PluginCompile<'a>> {
        let ctx = self.plugin_asset_context(plugin, packages, default_section, true)?;
        let spine =
            self.compile_spine(plugin, ctx.section, content_dir, packages, package_resolver)?;
        Ok(PluginCompile { ctx, spine })
    }

    /// Compile HTML to an in-memory VirtualFs for the dev server.
    ///
    /// Resolves assets (CSS/JS), copies them to the plugin output dir so the
    /// dev server can fall back to disk for them, compiles the Typst bundle, and
    /// injects CSS/JS `<link>`/`<script>` tags into each HTML entry before
    /// returning the VirtualFs. Typst's comemo layer caches unchanged sources, so
    /// this second compile after `run()` is near-instant on unchanged content.
    ///
    /// Returns `None` when the HTML plugin is not selected.
    pub fn compile_for_watch(&self) -> Result<Option<typst_bundle::VirtualFs>> {
        let typ_files = self.project.current_typ_files()?;
        if typ_files.is_empty() {
            return Err(RheoError::project_config("no .typ files found in project"));
        }

        // Whichever selected format declares the capability, not whichever is
        // called "html": a format wanting a dev server implements the trait.
        let Some((serving_plugin, live_reload)) = self
            .plugins
            .iter()
            .find_map(|p| p.live_reload().map(|lr| (p.as_ref(), lr)))
        else {
            return Ok(None);
        };

        // Reuses the rebuild number `run()` just assigned — this is that same
        // rebuild's dev-server half, not a rebuild of its own.
        self.begin_rebuild_timings(true);

        let default_section = PluginSection::default();
        let content_dir = resolve_effective_content_dir(&self.project);

        // Scanned per rebuild rather than once per `Build`: a `.typ` file
        // gaining an `@rheo/...` import mid-session must be picked up, and the
        // `Build` is only rebuilt when `rheo.toml` itself changes.
        let plugin_section: &PluginSection = self
            .project
            .config
            .plugin_sections
            .get(serving_plugin.name())
            .unwrap_or(&default_section);
        let (packages, package_resolver) =
            self.resolve_packages(&typ_files, plugin_section.auto_detect_packages.get())?;

        // Resolving copies CSS/JS to disk too, so the dev server can serve them
        // as a fallback for requests the VirtualFs does not satisfy. A failure
        // here is propagated rather than swallowed: the CLI's watch loop turns
        // it into a warning, whereas an empty asset map would silently serve
        // every page unstyled.
        let PluginCompile {
            ctx,
            spine: compiled,
        } = self.compile_plugin_spine(
            serving_plugin,
            &packages,
            &default_section,
            &content_dir,
            &package_resolver,
        )?;

        let CompiledSpine {
            files: virtual_fs,
            assets,
            ..
        } = compiled;

        // Build a page-path -> HTML string map from the non-asset (compiled
        // document) entries of this same virtual_fs, for `<rheo-content>`
        // placeholder resolution below. This path has no `CastVertebra`s to
        // walk (unlike `run()`, it doesn't call `flatten_bundle_outputs`), so
        // it shares only the scan/resolve logic via `ContentTransclusion`'s
        // map-based resolve variant. Entries in `assets` are excluded: those
        // are the bundle assets being transcluded INTO, not pages to
        // transclude FROM.
        let pages: HashMap<String, String> = virtual_fs
            .iter()
            .filter_map(|(vpath, bytes)| {
                let path_str = vpath.get_with_slash().trim_start_matches('/').to_string();
                if assets.contains(&path_str) {
                    return None;
                }
                Some((
                    path_str,
                    String::from_utf8_lossy(bytes.as_slice()).into_owned(),
                ))
            })
            .collect();

        // Scan for a `.rheo/head.html` control asset before consuming
        // `virtual_fs` below — reuses the same decode-or-error/unrecognized-warn
        // classification `ControlAssets::extract` uses on the `run()` path, so
        // an unrecognized `.rheo/*` member only ever warns in one shared place.
        let mut control_head_fragment: Option<String> = None;
        for (vpath, bytes) in virtual_fs.iter() {
            let path_str = vpath.get_with_slash().trim_start_matches('/').to_string();
            if let ControlAssetKind::HeadFragment(text) =
                ControlAssets::classify_asset(&path_str, bytes)?
            {
                control_head_fragment = Some(text);
            }
        }

        // Inject CSS/JS link tags into each HTML entry in memory, and rewrite
        // `<rheo-content>` placeholders in bundle-emitted assets, so `rheo
        // watch` serves the same transcluded bytes `rheo compile` writes to
        // disk. Assets stay in the returned VirtualFs so the dev server still
        // serves them. `.rheo/*` control assets are dropped entirely — never
        // served — mirroring the `run()` path's `ControlAssets::extract`.
        let mut injected = typst_bundle::VirtualFs::default();
        for (vpath, bytes) in virtual_fs {
            let path_str = vpath.get_with_slash().trim_start_matches('/').to_string();

            if ControlAssets::is_control_asset(&path_str) {
                continue;
            }

            if assets.contains(&path_str) {
                let bytes = match std::str::from_utf8(bytes.as_slice()) {
                    Ok(text) => {
                        match ContentTransclusion::rewrite_from_map(&path_str, text, &pages)? {
                            Some(rewritten) => {
                                typst::foundations::Bytes::new(rewritten.into_bytes())
                            }
                            None => bytes,
                        }
                    }
                    Err(_) => bytes,
                };
                injected.insert(vpath, bytes);
                continue;
            }

            let text = String::from_utf8_lossy(&bytes);
            let page = crate::plugins::PageAssets {
                assets: &ctx.resolved,
                head_fragment: control_head_fragment.as_deref(),
            }
            .page(&path_str, &text);
            match live_reload.rewrite_page(&page)? {
                Some(rewritten) => injected.insert(
                    vpath,
                    typst::foundations::Bytes::new(rewritten.into_bytes()),
                ),
                None => injected.insert(vpath, bytes),
            };
        }
        Ok(Some(injected))
    }

    /// Compile `plugin`'s spine and reduce it to disk-ready outputs: a
    /// flattened `(pages, assets)` split, `<rheo-content>` transclusion
    /// resolved, and `.rheo/*` control assets pulled out — everything a
    /// [`PluginContext`] and [`FormatPlugin::compile`] need, short of the
    /// compile call itself (kept in [`Build::run`] so only the plugin's own
    /// error is recorded-and-continued rather than propagated).
    fn prepare_plugin_run<'a>(
        &'a self,
        plugin: &dyn FormatPlugin,
        packages: &PackageIndex,
        default_section: &'a PluginSection,
        content_dir: &Path,
        package_resolver: &Arc<crate::packages::PackageResolver>,
    ) -> Result<PluginRunInputs<'a>> {
        let PluginCompile {
            ctx: plugin_assets,
            spine:
                CompiledSpine {
                    spine: virtual_spine,
                    files: virtual_fs,
                    assets,
                    bundle_source,
                    meta,
                    ligaments,
                    mint_owners,
                },
        } = self.compile_plugin_spine(
            plugin,
            packages,
            default_section,
            content_dir,
            package_resolver,
        )?;
        // Only the compile whose pages reach disk harvests: the ligaments must
        // describe the build directory, or a later edit reads as unchanged.
        // Overwrites rather than merges, across plugins and rebuilds alike.
        *self.ligaments.lock() = ligaments;
        // Likewise the spine a rebuild compares against: recorded here, not by
        // `compile_for_watch`, whose pages never reach disk — a page added
        // between the two would otherwise read as already built and narrow.
        self.spine_handles.lock().insert(
            plugin.name().to_string(),
            virtual_spine
                .vertebrae
                .iter()
                .map(|v| v.handle.clone())
                .collect(),
        );

        // Read-only debug artifact — never read back as an input. Written
        // under the plugin's build-dir output, which the watcher already
        // excludes wholesale, so this cannot self-trigger a rebuild loop.
        if let Some(source) = bundle_source {
            let debug_path = plugin_assets.output_dir.join(".rheo-bundle.typ");
            std::fs::write(&debug_path, source).map_err(|e| {
                RheoError::io(
                    e,
                    format!("writing bundle debug source to {}", debug_path.display()),
                )
            })?;
        }

        let (outputs, mut asset_files) = self.timed(phase::FLATTEN, Some(plugin.name()), || {
            flatten_bundle_outputs(
                virtual_fs,
                &assets,
                &virtual_spine,
                plugin.typst_format(),
                &meta,
            )
        });

        // THE TALLY, recorded here rather than after the plugin writes, because
        // this is where documents and raw assets are still distinguishable and
        // where both still carry their bytes. It is the pair of numbers that
        // identifies a project emitting per-page data it should emit once.
        self.timing.lock().record_outputs(
            outputs.len(),
            asset_files.len(),
            outputs.iter().map(|o| o.bytes.len()).sum::<usize>()
                + asset_files.iter().map(|(_, b)| b.len()).sum::<usize>(),
        );

        // Resolve any `<rheo-content>` placeholders bundle-emitted assets
        // (e.g. a marrow-minted Atom feed) contain, embedding the compiled
        // inner HTML of the pages they name. Runs before the
        // `embeds_bundle_assets` branch below so both loose-file HTML
        // assets and EPUB-embedded assets (built from this same
        // `asset_files`) get transcluded bytes. A no-op (byte-identical)
        // for an asset with no placeholder or non-UTF-8 bytes.
        ContentTransclusion::rewrite_assets(&outputs, &mut asset_files)?;

        // Pull bundle-root control assets (`.rheo/*`) out of the plugin
        // asset list before the plugin — or the EPUB embedding path,
        // which embeds straight from this same `asset_files` — ever sees
        // them. A no-op when the project has no `.rheo/*` assets.
        let (asset_files, control) = ControlAssets::extract(asset_files)?;

        debug!(
            plugin = plugin.name(),
            outputs = outputs.len(),
            assets = asset_files.len(),
            "spine compile produced outputs"
        );

        Ok(PluginRunInputs {
            output_dir: plugin_assets.output_dir,
            spine: virtual_spine,
            section: plugin_assets.section,
            resolved: plugin_assets.resolved,
            manifest_blocks: plugin_assets.manifest_blocks,
            outputs,
            asset_files,
            control,
            mint_owners,
        })
    }

    /// Compile the project across all selected plugins.
    ///
    /// Returns the per-format [`CompilationResults`] on full success. If any
    /// format fails, the failure is logged and an error is returned (the CLI maps
    /// this to a non-zero exit).
    pub fn run(&self) -> Result<CompilationResults> {
        let typ_files = self.project.current_typ_files()?;
        if typ_files.is_empty() {
            return Err(RheoError::project_config("no .typ files found in project"));
        }

        let mut results = CompilationResults::new();
        let default_section = PluginSection::default();

        // A full compile compiles every vertebra live, so a fed-back harvest
        // can only be stale.
        *self.incoming_ligaments.lock() = None;

        // Resolved once per rebuild, ahead of every plugin's own compile, so
        // they all write the same rebuild's trace rather than each claiming a
        // number of its own.
        self.begin_rebuild_timings(false);

        // CLEARED FIRST, so a `watch` session's summary describes the rebuild
        // the reader just waited for rather than the session's running total.
        // Fonts are the one phase this loses: they are scanned once per `Build`
        // and every rebuild after the first therefore reports none.
        let _ = self.take_timing();

        // Scan .typ files for package imports once, and resolve each imported
        // package (a directory probe plus a `typst.toml` parse) once — both
        // shared across every plugin in this build.
        let (packages, package_resolver) =
            self.resolve_packages(&typ_files, self.auto_detects_packages())?;

        let content_dir = resolve_effective_content_dir(&self.project);

        for plugin in &self.plugins {
            let mut prepared = self.prepare_plugin_run(
                plugin.as_ref(),
                &packages,
                &default_section,
                &content_dir,
                &package_resolver,
            )?;
            let resolver = AssetResolver::new(&self.project.root, &prepared.output_dir);

            let ctx = PluginContext {
                output_dir: &prepared.output_dir,
                config: prepared.section,
                page: crate::plugins::PageAssets {
                    assets: &prepared.resolved,
                    head_fragment: prepared.control.head_fragment.as_deref(),
                },
                bundle: crate::plugins::BundleInputs {
                    project: &self.project,
                    spine: &prepared.spine,
                    assets: &prepared.asset_files,
                },
            };

            // Assets are the lowest precedence tier — asset() < spine documents
            // < copy globs — so they land before the plugin writes its pages and
            // long before `copy_globs` runs below. A plugin that embeds bundle
            // assets itself (e.g. EPUB, via `ctx.bundle_assets`) takes over
            // placing them instead — a loose file next to a packaged container
            // would be unreachable from inside it.
            // Destinations this build itself wrote, i.e. the only ones a copy
            // glob can legitimately be said to clobber further down — a file
            // left over from an earlier build at the same path is not one.
            let mut bundle_outputs: HashSet<PathBuf> = HashSet::new();
            if !plugin.embeds_bundle_assets() {
                for (path, bytes) in &prepared.asset_files {
                    let dest = prepared.output_dir.join(path);
                    if let Some(parent) = dest.parent() {
                        std::fs::create_dir_all(parent).map_err(|e| {
                            RheoError::io(e, format!("creating directory for asset {path}"))
                        })?;
                    }
                    std::fs::write(&dest, bytes.as_slice())
                        .map_err(|e| RheoError::io(e, format!("writing asset {path}")))?;
                    bundle_outputs.insert(dest);
                }
            }

            let written = self.timed(phase::PLUGIN_WRITE, Some(plugin.name()), || {
                plugin.compile(ctx, &prepared.outputs)
            });
            match written {
                Ok(_) => {
                    let current: HashSet<String> = prepared
                        .outputs
                        .iter()
                        .map(|o| o.output_path.clone())
                        .collect();
                    let previous = self
                        .written_pages
                        .lock()
                        .insert(plugin.name().to_string(), current.clone());
                    if let Some(previous) = previous {
                        prune_stale_pages(&prepared.output_dir, &previous, &current);
                    }
                    self.mint_owners.lock().insert(
                        plugin.name().to_string(),
                        std::mem::take(&mut prepared.mint_owners),
                    );
                    // Apply copy globs after bundle output is written so that
                    // explicit copy patterns win over any colliding bundle output.
                    self.timed(phase::COPY_GLOBS, Some(plugin.name()), || {
                        resolver.copy_globs(
                            &self.project.config.copy,
                            &self.project.root,
                            None,
                            &bundle_outputs,
                        )?;
                        for block in &prepared.manifest_blocks {
                            resolver.copy_globs(
                                &block.assets.copy,
                                &block.source_root,
                                block.assets.dest.as_deref(),
                                &bundle_outputs,
                            )?;
                        }
                        for block in prepared.section.asset_blocks() {
                            resolver.copy_globs(
                                &block.copy,
                                &self.project.root,
                                block.dest.as_deref(),
                                &bundle_outputs,
                            )?;
                        }
                        Ok::<(), RheoError>(())
                    })?;
                    results.record_success(plugin.name());
                    info!(plugin = plugin.name(), "compilation succeeded");
                }
                Err(e) => {
                    error!(error = %e, "{} generation failed", plugin.name());
                    results.record_failure(plugin.name());
                }
            }
        }

        let names: Vec<&str> = self.plugins.iter().map(|p| p.name()).collect();
        results.log_summary(&names);

        // ONE LINE, AT INFO, EVERY BUILD. The page count and total bytes in it
        // are what identify a project emitting per-page data it should emit
        // once, and nobody has to have thought to ask for them; the full
        // per-phase breakdown is in the `debug!` stream beside it.
        info!("{}", self.timing.lock().summary());

        if results.has_failures() {
            if names.iter().any(|name| results.get(name).succeeded > 0) {
                return Err(RheoError::project_config(
                    "some formats failed to compile".to_string(),
                ));
            }
            return Err(RheoError::project_config(
                "all formats failed or no files were compiled".to_string(),
            ));
        }

        info!("compilation complete");
        self.has_built
            .store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(results)
    }

    /// Recompile after a `watch` edit, narrowing to a single vertebra (plus
    /// its ligament-bound dependents) when it's safe to, and falling back to
    /// [`Build::run`] otherwise. See [`Build::dispatch_decision`] for when
    /// narrowing is allowed and [`Build::narrow_one_plugin`] for how a
    /// changed key propagates to its dependents.
    ///
    /// `changed_paths` is the watcher's relevant changed-file set for this
    /// batch (content and asset paths alike — the dispatch below decides
    /// which it is). An empty set (should not happen from the watch loop)
    /// behaves exactly like a full rebuild.
    pub fn rebuild(&self, changed_paths: &[PathBuf]) -> Result<CompilationResults> {
        self.rebuild_observed(changed_paths, &mut |_| {})
    }

    /// [`Build::rebuild`], reporting progress as it goes. `on_round` receives
    /// each narrowed round's written output paths, after they are on disk;
    /// never called on the full path.
    pub fn rebuild_observed(
        &self,
        changed_paths: &[PathBuf],
        on_round: &mut dyn FnMut(&[String]),
    ) -> Result<CompilationResults> {
        *self.narrowed_outputs.lock() = None;
        self.narrowed_pruned.lock().clear();
        self.rebuild_skipped
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let changed_owned;
        let mut changed_paths = changed_paths;
        if !changed_paths.is_empty() {
            changed_owned = self.changed_bytes(changed_paths);
            if changed_owned.is_empty() {
                debug!("changed files are byte-identical to the last seen, skipping rebuild");
                self.rebuild_skipped
                    .store(true, std::sync::atomic::Ordering::Relaxed);
                return Ok(CompilationResults::new());
            }
            changed_paths = &changed_owned;
        }
        let result = self.rebuild_changed(changed_paths, on_round);
        if result
            .as_ref()
            .map_or(true, CompilationResults::has_failures)
        {
            let mut seen = self.seen_bytes.lock();
            for p in changed_paths {
                seen.remove(p);
            }
        }
        result
    }

    /// The rebuild proper, after the byte-identical skip check.
    fn rebuild_changed(
        &self,
        changed_paths: &[PathBuf],
        on_round: &mut dyn FnMut(&[String]),
    ) -> Result<CompilationResults> {
        let typ_files = self.project.current_typ_files()?;
        if typ_files.is_empty() {
            return Err(RheoError::project_config("no .typ files found in project"));
        }
        if changed_paths.is_empty() {
            return self.run();
        }

        let content_dir = resolve_effective_content_dir(&self.project);
        let default_section = PluginSection::default();
        let (packages, package_resolver) =
            self.resolve_packages(&typ_files, self.auto_detects_packages())?;

        let warm = self.has_built.load(std::sync::atomic::Ordering::Relaxed);

        // Resolve every plugin's spine (a directory scan — no Typst compile
        // yet) and decide whether this change set narrows for it. The first
        // plugin that cannot narrow sends the WHOLE rebuild to the full path,
        // rather than mixing a narrowed compile for one plugin with a full
        // one for another in the same rebuild.
        struct Plan<'a> {
            plugin: &'a dyn FormatPlugin,
            ctx: PluginAssetContext<'a>,
            spine: VirtualSpine,
            changed: HashSet<Handle>,
        }

        let mut plans: Vec<Plan> = Vec::with_capacity(self.plugins.len());
        let mut fallback: Option<String> = None;

        let buffers = Buffers::default();
        for plugin in &self.plugins {
            let ctx =
                self.plugin_asset_context(plugin.as_ref(), &packages, &default_section, true)?;
            let scan =
                self.resolve_spine_scan(plugin.as_ref(), ctx.section, &content_dir, &buffers)?;
            let marrow_ctx = self.resolve_marrow(
                plugin.as_ref(),
                ctx.section,
                &content_dir,
                &packages,
                &buffers,
            )?;
            let virtual_spine = self.build_virtual_spine(
                scan,
                marrow_ctx.marrow,
                marrow_ctx.marrow_prologue,
                &buffers,
            )?;

            if fallback.is_none() && plugin.assembles_whole_spine() {
                fallback = Some(format!(
                    "{} assembles the whole spine into one file; no narrowed path",
                    plugin.name()
                ));
            }
            if fallback.is_none()
                && let Some(built) = self.spine_handles.lock().get(plugin.name())
            {
                let now: HashSet<&Handle> =
                    virtual_spine.vertebrae.iter().map(|v| &v.handle).collect();
                let added = now.iter().filter(|h| !built.contains(**h)).count();
                let removed = built.iter().filter(|h| !now.contains(h)).count();
                if added + removed > 0 {
                    fallback = Some(format!(
                        "spine changed: {added} page(s) added, {removed} removed"
                    ));
                }
            }
            if fallback.is_some() {
                continue;
            }

            match Self::dispatch_decision(
                &virtual_spine,
                changed_paths,
                &self.project.root,
                warm,
                self.project.config.narrowed_rebuilds_enabled(),
            ) {
                RebuildDecision::Narrow(changed) => plans.push(Plan {
                    plugin: plugin.as_ref(),
                    ctx,
                    spine: virtual_spine,
                    changed,
                }),
                RebuildDecision::Full(reason) => fallback = Some(reason),
            }
        }

        let auto = (fallback.is_none() && self.project.config.narrow_mode() == NarrowMode::Auto)
            .then(|| {
                let changed: HashSet<Handle> = plans
                    .iter()
                    .flat_map(|p| p.changed.iter().cloned())
                    .collect();
                (changed, self.ligaments())
            });
        if let Some((changed, cached)) = &auto {
            fallback = self.auto_narrow.lock().blocker(changed, cached);
        }
        let learn = |results: CompilationResults| {
            if let Some((changed, before)) = &auto {
                self.auto_narrow
                    .lock()
                    .record(changed, before, &self.ligaments());
            }
            results
        };

        if let Some(reason) = fallback {
            RebuildPath::Full {
                reason: reason.clone(),
            }
            .log();
            return self.run().map(learn);
        }

        let mut results = CompilationResults::new();
        let mut max_rounds = 0usize;
        let mut all_recompiled: Vec<Handle> = Vec::new();
        let mut all_written: Vec<String> = Vec::new();
        let mut all_pruned: Vec<String> = Vec::new();

        for plan in &plans {
            match self.narrow_one_plugin(
                plan.plugin,
                &plan.ctx,
                &plan.spine,
                &plan.changed,
                &package_resolver,
                on_round,
            )? {
                NarrowOutcome::Fixpoint {
                    rounds,
                    handles,
                    written,
                    pruned,
                } => {
                    max_rounds = max_rounds.max(rounds);
                    for path in pruned {
                        if !all_pruned.contains(&path) {
                            all_pruned.push(path);
                        }
                    }
                    for h in handles {
                        if !all_recompiled.contains(&h) {
                            all_recompiled.push(h);
                        }
                    }
                    for path in written {
                        if !all_written.contains(&path) {
                            all_written.push(path);
                        }
                    }
                    results.record_success(plan.plugin.name());
                }
                NarrowOutcome::ThresholdExceeded(reason) => {
                    RebuildPath::Full { reason }.log();
                    return self.run().map(learn);
                }
            }
        }

        *self.narrowed_outputs.lock() = Some(all_written);
        *self.narrowed_pruned.lock() = all_pruned;

        RebuildPath::Narrowed {
            rounds: max_rounds,
            handles: all_recompiled,
        }
        .log();

        Ok(learn(results))
    }

    /// Classify `changed_paths` against `virtual_spine`: `[watch] narrow` must be
    /// opted into (`narrow_enabled`) — OFF BY DEFAULT, since rheo cannot know
    /// whether a project's packages read cross-vertebra data without going
    /// through ligaments, and narrowing by default would silently gut a page
    /// for any project that doesn't. Beyond that: every path must resolve to
    /// a spine vertebra `.typ` source, ligaments must already be cached
    /// (`warm`), and the layout must be `OnePerVertebra` (a `SingleCombined`
    /// bundle has no subset to narrow to). Any other case falls back to a
    /// full rebuild, with the reason named.
    fn dispatch_decision(
        virtual_spine: &VirtualSpine,
        changed_paths: &[PathBuf],
        project_root: &Path,
        warm: bool,
        narrow_enabled: bool,
    ) -> RebuildDecision {
        if !narrow_enabled {
            return RebuildDecision::Full(
                "narrowed compiles not enabled ([watch] narrow = false)".to_string(),
            );
        }
        if !matches!(virtual_spine.layout, SpineLayout::OnePerVertebra { .. }) {
            return RebuildDecision::Full(
                "combined (non-per-vertebra) layout has no narrowed-compile path".to_string(),
            );
        }
        if !warm {
            return RebuildDecision::Full(
                "no cached ligaments yet (first build of this session)".to_string(),
            );
        }

        let canon = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        let prelude_path = virtual_spine
            .vertebra_prelude
            .as_ref()
            .map(|p| canon(&project_root.join(&p.path)));
        let marrow_paths: HashSet<PathBuf> = virtual_spine
            .marrow
            .iter()
            .chain(&virtual_spine.marrow_prologue)
            .map(|m| canon(&project_root.join(&m.origin)))
            .collect();

        let mut handles = HashSet::new();
        for path in changed_paths {
            let changed = canon(path);
            if prelude_path.as_deref() == Some(changed.as_path()) {
                return RebuildDecision::Full(format!("spine prelude changed: {}", path.display()));
            }
            if marrow_paths.contains(&changed) {
                return RebuildDecision::Full(format!("marrow changed: {}", path.display()));
            }
            let vertebra = virtual_spine
                .vertebrae
                .iter()
                .find(|v| canon(&project_root.join(&v.rel_path)) == changed);
            match vertebra {
                Some(v) => {
                    handles.insert(v.handle.clone());
                }
                None => {
                    return RebuildDecision::Full(format!(
                        "non-vertebra file changed: {}",
                        path.display()
                    ));
                }
            }
        }
        if handles.is_empty() {
            return RebuildDecision::Full("no vertebra source in change set".to_string());
        }
        RebuildDecision::Narrow(handles)
    }

    /// Run one plugin's narrowed-compile fixpoint loop (decisions 4-6): see
    /// [`Build::chase`]. Each round compiles its handles and writes their
    /// outputs. Returns the total round count and every handle recompiled
    /// across every round on success, or a fallback reason (decision 6's
    /// threshold) that aborts the WHOLE rebuild to a full one.
    #[allow(clippy::too_many_arguments)]
    fn narrow_one_plugin(
        &self,
        plugin: &dyn FormatPlugin,
        ctx: &PluginAssetContext<'_>,
        virtual_spine: &VirtualSpine,
        changed: &HashSet<Handle>,
        package_resolver: &Arc<crate::packages::PackageResolver>,
        on_round: &mut dyn FnMut(&[String]),
    ) -> Result<NarrowOutcome> {
        let equation_style = Self::existing_equation_style(plugin, ctx, virtual_spine);
        let mut written: Vec<String> = Vec::new();
        let mut emitted_pages: HashSet<String> = HashSet::new();
        let mut minted: MintOwners = MintOwners::new();

        let chased = self.chase(
            virtual_spine.vertebrae.len(),
            changed,
            self.ligaments(),
            &mut |round_handles, cached| {
                self.begin_rebuild_timings(false);
                let (
                    pass,
                    Harvest {
                        ligaments: harvested,
                        mint_owners,
                    },
                ) = self.compile_bundle_subset(
                    plugin,
                    virtual_spine,
                    round_handles,
                    cached.clone(),
                    package_resolver,
                )?;
                minted.extend(mint_owners);

                let (this_round_written, this_round_pages) = self.write_subset_outputs(
                    plugin,
                    ctx,
                    virtual_spine,
                    pass,
                    equation_style.as_deref(),
                )?;
                // Every round, not only at the fixpoint: a later round's
                // `ThresholdExceeded` falls back to a full run, which must still
                // prune what this round wrote.
                self.written_pages
                    .lock()
                    .entry(plugin.name().to_string())
                    .or_default()
                    .extend(this_round_pages.iter().cloned());
                emitted_pages.extend(this_round_pages);
                for path in &this_round_written {
                    if !written.contains(path) {
                        written.push(path.clone());
                    }
                }
                on_round(&this_round_written);
                Ok(Some(harvested))
            },
            &mut |cached| *self.ligaments.lock() = cached.clone(),
        )?;

        Ok(match chased {
            Chase::Settled { rounds, order, .. } => {
                let seen: HashSet<Handle> = order.iter().cloned().collect();
                let pruned = self.prune_narrowed(plugin, ctx, &seen, &emitted_pages, minted);
                NarrowOutcome::Fixpoint {
                    rounds,
                    handles: order,
                    written,
                    pruned,
                }
            }
            Chase::Exceeded(reason) => NarrowOutcome::ThresholdExceeded(reason),
            Chase::Aborted => unreachable!("a writing round never aborts"),
        })
    }

    /// The narrowed fixpoint: `round` compiles a set of handles against the
    /// ligament cache and returns what they harvested, `None` when the
    /// compile failed and the chase must stop. The attaches that moved
    /// between the cache and the harvest name the keys whose binders are the
    /// next round's handles, until a round finds nothing new. `store` sees
    /// the cache after every round. `total_vertebrae` sets decision 6's
    /// threshold.
    fn chase(
        &self,
        total_vertebrae: usize,
        changed: &HashSet<Handle>,
        mut cached: Ligaments,
        round: &mut ChaseRound<'_>,
        store: &mut dyn FnMut(&Ligaments),
    ) -> Result<Chase> {
        let threshold = (total_vertebrae as f64 * NARROWED_REBUILD_DEPENDENT_FRACTION)
            .floor()
            .max(1.0);

        let mut round_handles = changed.clone();
        let mut seen: HashSet<Handle> = HashSet::new();
        let mut order: Vec<Handle> = Vec::new();
        let mut rounds = 0usize;

        loop {
            rounds += 1;
            if rounds > NARROWED_REBUILD_MAX_ROUNDS {
                return Ok(Chase::Exceeded(format!(
                    "narrowed rebuild did not settle within {NARROWED_REBUILD_MAX_ROUNDS} rounds"
                )));
            }
            for h in &round_handles {
                if seen.insert(h.clone()) {
                    order.push(h.clone());
                }
            }

            let Some(harvested) = round(&round_handles, &cached)? else {
                return Ok(Chase::Aborted);
            };

            let mut changed_keys: HashSet<String> = HashSet::new();
            for handle in &round_handles {
                let old = cached.per_page.get(handle).cloned().unwrap_or_default();
                let new = harvested.per_page.get(handle).cloned().unwrap_or_default();
                changed_keys.extend(Self::diff_attach_keys(&old.attaches, &new.attaches));
                if new.attaches.is_empty() && new.binds.is_empty() {
                    cached.per_page.remove(handle);
                } else {
                    cached.per_page.insert(handle.clone(), new);
                }
            }

            store(&cached);

            let dependents: HashSet<Handle> = if changed_keys.is_empty() {
                HashSet::new()
            } else {
                cached
                    .per_page
                    .iter()
                    .filter(|(h, _)| !round_handles.contains(*h))
                    .filter(|(_, lig)| lig.binds.iter().any(|b| bind_matches(b, &changed_keys)))
                    .map(|(h, _)| h.clone())
                    .collect()
            };

            if dependents.is_empty() {
                return Ok(Chase::Settled {
                    rounds,
                    order,
                    ligaments: cached,
                });
            }
            if dependents.len() as f64 > threshold {
                return Ok(Chase::Exceeded(format!(
                    "dependent set ({} vertebra(e)) exceeded the {:.0}% narrowed-rebuild threshold",
                    dependents.len(),
                    NARROWED_REBUILD_DEPENDENT_FRACTION * 100.0
                )));
            }

            round_handles = dependents;
        }
    }

    /// The narrowed rebuild's prune, run once at the fixpoint. `recompiled`
    /// is R, every handle any round compiled; `emitted` is E, every page any
    /// round wrote; `minted` is the owners those rounds harvested. Deletes
    /// { p : owner[p] in R and p not in E } — a page whose owner compiled and
    /// did not mint it — then folds `minted` in, last writer wins.
    ///
    /// A page with no declared owner, or one owned by a vertebra outside R,
    /// is never touched: a narrowed compile emits only the pages of the
    /// vertebrae it compiled, so that page's absence says nothing. Returns
    /// the pruned paths, sorted.
    fn prune_narrowed(
        &self,
        plugin: &dyn FormatPlugin,
        ctx: &PluginAssetContext<'_>,
        recompiled: &HashSet<Handle>,
        emitted: &HashSet<String>,
        minted: MintOwners,
    ) -> Vec<String> {
        let mut all = self.mint_owners.lock();
        let owners = all.entry(plugin.name().to_string()).or_default();
        let stale: HashSet<String> = owners
            .iter()
            .filter(|(path, owner)| recompiled.contains(*owner) && !emitted.contains(*path))
            .map(|(path, _)| path.clone())
            .collect();
        owners.retain(|path, _| !stale.contains(path));
        owners.extend(minted);
        drop(all);
        if stale.is_empty() {
            return Vec::new();
        }

        prune_stale_pages(&ctx.output_dir, &stale, emitted);
        if let Some(pages) = self.written_pages.lock().get_mut(plugin.name()) {
            pages.retain(|path| !stale.contains(path));
        }
        let mut pruned: Vec<String> = stale.into_iter().collect();
        pruned.sort();
        debug!(plugin = plugin.name(), pruned = ?pruned, "pruned minted page(s) a recompiled vertebra stopped minting");
        pruned
    }

    /// The set of keys whose attached values differ between `old` and `new`
    /// — added, removed, or changed (multiset comparison per key, since one
    /// page may attach the same key more than once). Decision 4's "a changed
    /// set means a key was added, removed, or its value changed."
    ///
    /// Values compare by `hash128`, not `==`: Typst's `==` on a `context`
    /// element ignores its closure, while comemo (and so the ligament store's
    /// per-key token) keys on the hash. This relies on an edit keeping the
    /// spans of everything it did not touch (`crate::parser::cache::source`).
    fn diff_attach_keys(
        old: &[(String, typst::foundations::Value)],
        new: &[(String, typst::foundations::Value)],
    ) -> HashSet<String> {
        fn group(items: &[(String, typst::foundations::Value)]) -> HashMap<&str, Vec<u128>> {
            let mut m: HashMap<&str, Vec<u128>> = HashMap::new();
            for (k, v) in items {
                m.entry(k.as_str())
                    .or_default()
                    .push(typst::utils::hash128(v));
            }
            m
        }
        fn multiset_eq(a: &[u128], b: &[u128]) -> bool {
            let (mut a, mut b) = (a.to_vec(), b.to_vec());
            a.sort_unstable();
            b.sort_unstable();
            a == b
        }

        let old_g = group(old);
        let new_g = group(new);
        let keys: HashSet<&str> = old_g.keys().chain(new_g.keys()).copied().collect();
        keys.into_iter()
            .filter(|key| {
                let a = old_g.get(key).map(Vec::as_slice).unwrap_or(&[]);
                let b = new_g.get(key).map(Vec::as_slice).unwrap_or(&[]);
                !multiset_eq(a, b)
            })
            .map(str::to_string)
            .collect()
    }

    /// What a compile of only `subset` of `virtual_spine` (marrow still
    /// spliced in full) is handed: the moulded bundle and its global context.
    fn subset_inputs(
        &self,
        plugin: &dyn FormatPlugin,
        virtual_spine: &VirtualSpine,
        subset: &HashSet<Handle>,
    ) -> (MouldedBundle, crate::synth::typst_literal::TypstLiteral) {
        let moulded = virtual_spine.mould_subset(subset);
        let reset_footnotes = self
            .project
            .config
            .plugin_section(plugin.name())
            .reset_footnotes
            .get();
        let bundle = MouldedBundle {
            main: moulded.main,
            main_map: moulded.main_map,
            sources: Arc::new(moulded.sources),
            rheo_context: Arc::new(virtual_spine.vertebra_injections()),
            bundle_source: None,
            reset_footnotes,
        };
        let target = plugin.rheo_target();
        let context = virtual_spine.global_context(FormatContext {
            target,
            ext: target.map(|_| plugin.extension()),
            reset_footnotes,
            title_overrides: &HashMap::new(),
        });
        (bundle, context)
    }

    /// Compile only `subset` of `virtual_spine` (marrow still spliced in
    /// full), feeding `incoming` onto `sys.inputs.rheo-ligaments`, and
    /// harvest the result. The shared step behind every round of
    /// [`Build::narrow_one_plugin`].
    fn compile_bundle_subset(
        &self,
        plugin: &dyn FormatPlugin,
        virtual_spine: &VirtualSpine,
        subset: &HashSet<Handle>,
        incoming: Ligaments,
        resolver: &Arc<crate::packages::PackageResolver>,
    ) -> Result<(CompiledBundlePass, Harvest)> {
        let (moulded_bundle, global_context) = self.subset_inputs(plugin, virtual_spine, subset);

        // The feed is the whole cache, whichever pages compile, so the library
        // hashes the same every round. A recompiled page's fed copy can be
        // stale; the reader (rookery's `_reg-final`) drops it.
        self.set_incoming_ligaments(incoming);

        let pass = self.compile_bundle_once(plugin, &moulded_bundle, global_context, resolver)?;

        let known_handles: HashSet<Handle> = virtual_spine
            .vertebrae
            .iter()
            .map(|v| v.handle.clone())
            .collect();
        let harvested = Self::harvest(&pass.bundle, &known_handles);
        Ok((pass, harvested))
    }

    /// The equation `<style>` block of the build's existing HTML output, read
    /// off the first spine page on disk. typst-html emits it on every page of
    /// a compile that has math anywhere, but a narrowed compile sees only its
    /// own vertebrae, so the rewritten pages would otherwise lose it.
    fn existing_equation_style(
        plugin: &dyn FormatPlugin,
        ctx: &PluginAssetContext<'_>,
        spine: &VirtualSpine,
    ) -> Option<String> {
        if plugin.typst_format() != TypstFormat::Html {
            return None;
        }
        let page = spine
            .vertebrae
            .iter()
            .find_map(|v| std::fs::read_to_string(ctx.output_dir.join(&v.output_path)).ok())?;
        crate::html_dom::HtmlDom::equation_style(&page).map(str::to_string)
    }

    /// Flatten and write one narrowed-compile round's outputs. Writes ONLY
    /// the files this round produced (decision 3) — no copy-glob pass, no
    /// build-dir wipe, nothing else on disk is touched. Returns the relative
    /// output path of every file written this round, for
    /// [`Build::narrowed_outputs`], and separately the pages among them
    /// (bundle assets excluded), for `written_pages` and the narrowed prune.
    fn write_subset_outputs(
        &self,
        plugin: &dyn FormatPlugin,
        ctx: &PluginAssetContext<'_>,
        virtual_spine: &VirtualSpine,
        pass: CompiledBundlePass,
        equation_style: Option<&str>,
    ) -> Result<(Vec<String>, Vec<String>)> {
        let (mut outputs, mut asset_files) = flatten_bundle_outputs(
            pass.files,
            &pass.assets,
            virtual_spine,
            plugin.typst_format(),
            &pass.meta,
        );
        ContentTransclusion::rewrite_assets_with_fallback(&outputs, &mut asset_files, |page| {
            std::fs::read_to_string(ctx.output_dir.join(page)).ok()
        })?;
        if let Some(style) = equation_style {
            for output in outputs.iter_mut().filter(|o| o.format == TypstFormat::Html) {
                let html = String::from_utf8_lossy(output.bytes.as_slice());
                if let Some(html) = crate::html_dom::HtmlDom::with_equation_style(&html, style)? {
                    output.bytes = typst::foundations::Bytes::new(html.into_bytes());
                }
            }
        }
        let (asset_files, control) = ControlAssets::extract(asset_files)?;

        let pages: Vec<String> = outputs.iter().map(|o| o.output_path.clone()).collect();
        let mut written = pages.clone();

        if !plugin.embeds_bundle_assets() {
            for (path, bytes) in &asset_files {
                let dest = ctx.output_dir.join(path);
                if let Some(parent) = dest.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| {
                        RheoError::io(e, format!("creating directory for asset {path}"))
                    })?;
                }
                std::fs::write(&dest, bytes.as_slice())
                    .map_err(|e| RheoError::io(e, format!("writing asset {path}")))?;
            }
            written.extend(asset_files.iter().map(|(path, _)| path.clone()));
        }

        let plugin_ctx = PluginContext {
            output_dir: &ctx.output_dir,
            config: ctx.section,
            page: crate::plugins::PageAssets {
                assets: &ctx.resolved,
                head_fragment: control.head_fragment.as_deref(),
            },
            bundle: crate::plugins::BundleInputs {
                project: &self.project,
                spine: virtual_spine,
                assets: &asset_files,
            },
        };
        plugin.compile(plugin_ctx, &outputs)?;
        Ok((written, pages))
    }
}

/// Age Typst's memo cache by one and drop whatever has gone ten rebuilds
/// without a hit.
///
/// A LONG-RUNNING PROCESS MUST CALL THIS BETWEEN COMPILES; a one-shot one must
/// not. Typst memoizes through `comemo`, whose cache is global and never shrinks
/// on its own, so every generation of every memoized value is retained until
/// something evicts it. MEASURED on a project emitting 360 pages and 43 MB of
/// HTML, `rheo watch` grew by about 2.6 GB per rebuild with no ceiling —
/// 20.9 GB after six edits, 31.5 GB after ten — while rebuild latency crept
/// from 15.0s to 17.6s. The growth tracks how much DISTINCT OUTPUT a rebuild
/// produces rather than the rebuild count, so the same session against a
/// version of that project emitting 4.9 MB stayed flat at 41 MB: a small
/// project never notices this and a large one dies of it.
///
/// `max_age` of 10 is typst-cli's own figure. An entry's age grows by one per
/// eviction and resets to zero on a hit, so a value survives ten rebuilds after
/// it was last useful, and the cache therefore holds up to ten generations of
/// whatever a rebuild produces. LOWER trades rebuild speed for memory, HIGHER
/// the reverse; zero would clear the cache outright, which is what makes an
/// unchanged-file rebuild cost a full compile instead of a fraction of one.
///
/// TEN IS KEPT DELIBERATELY, and the measurement is here so it need not be
/// taken again. On the 43 MB project above both values BOUND the session and
/// differ only in where: `10` plateaus at 23.6 GB by the eleventh rebuild and
/// holds (about +50 MB a rebuild after that, allocator noise), `4` plateaus at
/// 14.9 GB by the fourteenth. An unchanged-bytes rebuild cost 2.1-2.3s under
/// both, so the cheap signal cannot separate them — and what a low `max_age`
/// really costs is a workflow that RETURNS to an earlier state (an undo, a
/// branch switch, edits alternating between two files), which that signal does
/// not exercise at all. So the upstream default stands rather than a number
/// tuned against one project's pathological case: a project emitting 43 MB a
/// build is one emitting per-page data it should emit once, and fixing THAT
/// took the same session's steady state from 23.6 GB to 41 MB.
///
/// A one-shot `rheo compile` exits straight after its build, so calling this
/// there is pure cost for a cache nothing will read again. `max_age` is
/// `[watch] cache_size`, and `0` empties the cache so every rebuild compiles cold.
pub fn evict_compile_cache(max_age: usize) {
    comemo::evict(max_age);
}

/// Split a compiled bundle's flat path→bytes map into plugin-facing documents
/// and raw assets.
///
/// `VirtualPath::get_with_slash()` gives the path string (e.g. `"/intro.html"`);
/// the leading `/` is stripped to produce a relative filename. Each document's
/// title/date/description/keywords/author are read from its Typst-resolved
/// `DocumentMeta` in `meta` (Typst's own realization — see
/// [`Build::compile_spine`]), falling back to the matching spine `Vertebra`'s
/// purely path-derived title when no `DocumentMeta` exists for the output
/// (shouldn't normally happen for a real document, but keeps nothing blank);
/// `date` has no such fallback, since `Vertebra` no longer carries one.
/// The matching `Vertebra` is still used to detect `contributed` outputs (no
/// matching vertebra at all, e.g. a combined output or a marrow contribution).
/// Paths in `assets` came from an `asset()` element rather than a `document()`
/// one, so they are returned separately to be written verbatim — handing them
/// to the format plugin would treat raw bytes as a page.
fn flatten_bundle_outputs(
    virtual_fs: typst_bundle::VirtualFs,
    assets: &HashSet<String>,
    spine: &VirtualSpine,
    format: TypstFormat,
    meta: &HashMap<String, DocumentMeta>,
) -> (Vec<CastVertebra>, Vec<(String, typst::foundations::Bytes)>) {
    let mut documents = Vec::new();
    let mut asset_files = Vec::new();

    for (vpath, bytes) in virtual_fs {
        let output_path = vpath.get_with_slash().trim_start_matches('/').to_string();
        if assets.contains(&output_path) {
            asset_files.push((output_path, bytes));
            continue;
        }
        let vertebra = spine
            .vertebrae
            .iter()
            .find(|v| v.output_path == output_path);
        let doc_meta = meta.get(&output_path);
        documents.push(CastVertebra {
            title: doc_meta
                .and_then(DocumentMeta::title)
                .map(str::to_string)
                .or_else(|| vertebra.map(|v| v.title.clone()))
                .unwrap_or_default(),
            date: doc_meta.and_then(DocumentMeta::date),
            description: doc_meta
                .and_then(DocumentMeta::description)
                .map(str::to_string),
            keywords: doc_meta
                .map(|m| {
                    m.keywords()
                        .iter()
                        .map(|k| k.to_string())
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default(),
            author: doc_meta
                .map(|m| {
                    m.author()
                        .iter()
                        .map(|a| a.to_string())
                        .collect::<Vec<String>>()
                })
                .unwrap_or_default(),
            output_path,
            bytes,
            format,
            contributed: vertebra.is_none(),
        });
    }

    (documents, asset_files)
}

/// Determine which format names to compile.
///
/// Priority: explicit `enabled` list → config `formats` → all plugins.
fn determine_formats(
    enabled: Vec<String>,
    config_defaults: &[String],
    all: &[Box<dyn FormatPlugin>],
) -> Vec<String> {
    if !enabled.is_empty() {
        return enabled;
    }
    if !config_defaults.is_empty() {
        return config_defaults.to_vec();
    }
    all.iter().map(|p| p.name().to_string()).collect()
}

/// Keep only the plugins whose names appear in `formats`.
fn plugins_for_formats(
    formats: &[String],
    all: Vec<Box<dyn FormatPlugin>>,
) -> Vec<Box<dyn FormatPlugin>> {
    all.into_iter()
        .filter(|p| formats.iter().any(|f| f == p.name()))
        .collect()
}

/// Create `dir` if missing, naming `plugin_name` in any IO error.
/// Delete pages in `previous` but not `current` from `output_dir`, then any
/// parent directories that emptied. Paths that could leave `output_dir` are skipped.
/// Whether a ligament bind is hit by this round's changed keys. A bind ending
/// in `*` is a prefix bind matching any changed key that starts with the text
/// before it (so a bare `*` matches every change); anything else is exact.
fn bind_matches(bind: &str, changed_keys: &HashSet<String>) -> bool {
    changed_keys.contains(bind)
        || bind
            .strip_suffix('*')
            .is_some_and(|prefix| changed_keys.iter().any(|k| k.starts_with(prefix)))
}

fn prune_stale_pages(output_dir: &Path, previous: &HashSet<String>, current: &HashSet<String>) {
    for path in previous.difference(current) {
        let rel = Path::new(path);
        if !rel.is_relative() || !rel.components().all(|c| matches!(c, Component::Normal(_))) {
            continue;
        }
        let file = output_dir.join(rel);
        match std::fs::remove_file(&file) {
            Ok(()) => debug!(path = %file.display(), "pruned stale page"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => {
                warn!(path = %file.display(), error = %e, "could not prune stale page");
                continue;
            }
        }
        for dir in file.ancestors().skip(1).take_while(|d| *d != output_dir) {
            if std::fs::remove_dir(dir).is_err() {
                break;
            }
        }
    }
}

fn ensure_output_dir(dir: &Path, plugin_name: &str) -> Result<()> {
    std::fs::create_dir_all(dir)
        .map_err(|e| RheoError::io(e, format!("creating output directory for {plugin_name}")))
}

/// Turn a `typst-timing` raw span into the `(file, line)` pair its JSON trace
/// records, resolving it off `world`. `None` for a detached span or one whose
/// source has since gone missing.
#[cfg(feature = "timings")]
fn resolve_timing_span(world: &RheoWorld, raw: NonZeroU64) -> Option<(String, u32)> {
    let span = typst::syntax::Span::from_raw(raw);
    let id = span.id()?;
    let source = world.source(id).ok()?;
    let range = typst::WorldExt::range(world, span)?;
    let line = source.lines().byte_to_line(range.start)?;
    Some((format!("{id:?}"), line as u32 + 1))
}

/// The file name for one rebuild's numbered timings trace, under
/// `Build::begin_rebuild_timings`'s directory mode: `rebuild-000.json`, then
/// `rebuild-001.json`, ...; `devserver` suffixes the `--open` dev-server's
/// extra compile for the same rebuild number, e.g. `rebuild-000-devserver.json`.
fn rebuild_trace_filename(idx: usize, devserver: bool) -> String {
    if devserver {
        format!("rebuild-{idx:03}-devserver.json")
    } else {
        format!("rebuild-{idx:03}.json")
    }
}

/// A project marrow file's text, with the project-relative display path it
/// was read from; `None` when it does not exist. Any other read error is
/// fatal — a marrow present but unreadable would otherwise mint none of the
/// pages it exists to mint, on a green build.
fn read_marrow_at(root: &Path, path: &Path, buffers: &Buffers) -> Result<Option<MarrowSource>> {
    match buffers.read_to_string(path) {
        Ok(text) => {
            let origin = pathdiff::diff_paths(path, root)
                .unwrap_or_else(|| path.to_path_buf())
                .to_string_lossy()
                .into_owned();
            Ok(Some(MarrowSource { origin, text }))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(RheoError::io(
            e,
            format!("reading marrow file '{}'", path.display()),
        )),
    }
}

/// Pre-warms `package_imports` (when `auto_detect` is on), resolves them into a
/// [`PackageIndex`], and rejects any package whose declared
/// `[tool.rheo] min_version` exceeds this build.
///
/// Pre-warming must precede the index: the index is a directory probe, so a
/// package Typst would only download at compile time is invisible to it — the
/// build then silently emits none of that package's declared assets.
fn prewarm_and_resolve(
    package_imports: &[String],
    auto_detect: bool,
    resolver: &crate::packages::PackageResolver,
) -> Result<PackageIndex> {
    if auto_detect {
        crate::packages::prewarm_packages(package_imports, resolver);
    }
    let packages = PackageIndex::resolved(package_imports, resolver);
    packages.check_min_versions()?;
    packages.check_source_availability()?;
    Ok(packages)
}

/// Auto-detected manifest asset blocks for `plugin_section`'s format, or
/// none when the section disables package auto-detection.
fn manifest_blocks_for(
    packages: &PackageIndex,
    plugin_section: &PluginSection,
    format_name: &str,
) -> Vec<crate::plugins::PackageAssets> {
    if plugin_section.auto_detect_packages.get() {
        packages.manifest_assets(format_name)
    } else {
        vec![]
    }
}

/// Resolve a path relative to a base directory (absolute paths pass through).
fn resolve_path(base: &Path, path: &Path) -> PathBuf {
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        base.join(path)
    }
}

/// Resolve the build directory with priority: CLI arg > config > default (`None`).
pub fn resolve_build_dir(
    project: &ProjectConfig,
    cli_build_dir: Option<PathBuf>,
) -> Result<Option<PathBuf>> {
    if let Some(cli_path) = cli_build_dir {
        let cwd =
            std::env::current_dir().map_err(|e| RheoError::io(e, "getting current directory"))?;
        debug!(dir = %cli_path.display(), "build directory");
        Ok(Some(resolve_path(&cwd, &cli_path)))
    } else if let Some(config_path) = &project.config.build_dir {
        let resolved = resolve_path(&project.root, Path::new(config_path));
        debug!(dir = %resolved.display(), "build directory");
        Ok(Some(resolved))
    } else {
        Ok(None)
    }
}

/// Resolve the effective content directory for a project.
///
/// If `content_dir` is set in config, use it. Otherwise, if `project.root/content/`
/// exists and all `.typ` files in the project are under it, treat it as the implicit
/// content root so that file stems are relative to `content/` (not the project root).
pub fn resolve_effective_content_dir(project: &ProjectConfig) -> PathBuf {
    if let Some(dir) = project.config.resolve_content_dir(&project.root) {
        return dir;
    }
    let candidate = project.root.join("content");
    if candidate.is_dir()
        && !project.typ_files.is_empty()
        && project.typ_files.iter().all(|f| f.starts_with(&candidate))
    {
        debug!(content_dir = %candidate.display(), "auto-detected content directory");
        return candidate;
    }
    project.root.clone()
}

/// Resolve font directories with autoscan, config, and CLI precedence.
fn resolve_font_dirs(project: &ProjectConfig, cli_font_dirs: &[PathBuf]) -> Result<Vec<PathBuf>> {
    let mut dirs = Vec::new();

    if project.config.font_dirs.is_empty() {
        let autoscan_dir = project.root.join("fonts");
        if autoscan_dir.is_dir() {
            debug!(dir = %autoscan_dir.display(), "auto-discovered font directory");
            dirs.push(autoscan_dir);
        }
    } else {
        dirs.extend(project.config.resolve_font_dirs(&project.root));
    }

    let cwd = std::env::current_dir().map_err(|e| RheoError::io(e, "getting current directory"))?;
    for dir in cli_font_dirs {
        dirs.push(resolve_path(&cwd, dir));
    }

    Ok(dirs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BUNDLE_MAIN_PATH;
    use std::sync::Mutex;
    use typst::foundations::{Repr, Value};

    /// What `Build::run` handed the plugin for each output: its path, its
    /// resolved title, and its compiled bytes as text. `CastVertebra` itself is
    /// not `Clone`, and these three are all any test here asserts on.
    #[derive(Default)]
    struct Captured(Mutex<Vec<(String, String, String)>>);

    impl Captured {
        fn field(
            &self,
            output_path: &str,
            pick: impl Fn(&(String, String, String)) -> String,
        ) -> String {
            let outputs = self.0.lock().unwrap();
            outputs
                .iter()
                .find(|(path, _, _)| path == output_path)
                .map(pick)
                .unwrap_or_else(|| {
                    panic!(
                        "no output for {output_path}; got {:?}",
                        outputs.iter().map(|(p, _, _)| p).collect::<Vec<_>>()
                    )
                })
        }

        fn title(&self, output_path: &str) -> String {
            self.field(output_path, |(_, title, _)| title.clone())
        }

        fn html(&self, output_path: &str) -> String {
            self.field(output_path, |(_, _, html)| html.clone())
        }
    }

    /// An `html` plugin that records every output it is handed.
    struct CapturingPlugin(Arc<Captured>);

    impl FormatPlugin for CapturingPlugin {
        fn name(&self) -> &'static str {
            "html"
        }
        fn compile(&self, _ctx: PluginContext<'_>, outputs: &[CastVertebra]) -> Result<()> {
            self.0.0.lock().unwrap().extend(outputs.iter().map(|o| {
                (
                    o.output_path.clone(),
                    o.title.clone(),
                    String::from_utf8_lossy(o.bytes.as_slice()).into_owned(),
                )
            }));
            Ok(())
        }
    }

    /// Run `project` through a `CapturingPlugin` and return what it saw.
    fn run_capturing(project: ProjectConfig) -> Arc<Captured> {
        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        Build::prepare(project, vec![plugin], BuildOptions::default())
            .expect("prepare build")
            .run()
            .expect("run build");
        captured
    }

    fn plugin_names(all: &[Box<dyn FormatPlugin>]) -> Vec<String> {
        all.iter().map(|p| p.name().to_string()).collect()
    }

    struct FakePlugin(&'static str);
    impl FormatPlugin for FakePlugin {
        fn name(&self) -> &'static str {
            self.0
        }
        fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> crate::Result<()> {
            Ok(())
        }
    }

    fn fake_all() -> Vec<Box<dyn FormatPlugin>> {
        vec![
            Box::new(FakePlugin("html")),
            Box::new(FakePlugin("pdf")),
            Box::new(FakePlugin("epub")),
        ]
    }

    /// A bundle flattens documents and assets into one path→bytes map, so an
    /// `asset()` output would otherwise reach the format plugin as if it were a
    /// page. `flatten_bundle_outputs` keeps the two apart. No `DocumentMeta` is
    /// supplied for this test's output, so its title falls back to the matching
    /// `Vertebra`'s path-derived title.
    #[test]
    fn test_flatten_bundle_outputs_separates_assets_from_documents() {
        use crate::reticulate::spine::{SpineLayout, Vertebra, VirtualSpine};
        use typst::foundations::Bytes;
        use typst_syntax::VirtualPath;

        let spine = VirtualSpine {
            vertebrae: vec![Vertebra {
                rel_path: "content/index.typ".into(),
                output_path: "index.html".into(),
                handle: "index".into(),
                extra_handles: vec![],
                emit_handle: true,
                title: "Index".into(),
                source: String::new(),
                synthesized: false,
            }],
            layout: SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            },
            tree: vec![],
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        };

        let mut virtual_fs = typst_bundle::VirtualFs::default();
        virtual_fs.insert(
            VirtualPath::new("index.html").expect("valid virtual path"),
            Bytes::new(b"<html></html>".to_vec()),
        );
        virtual_fs.insert(
            VirtualPath::new("data/x.json").expect("valid virtual path"),
            Bytes::new(b"{}".to_vec()),
        );

        let assets = HashSet::from(["data/x.json".to_string()]);
        let meta = HashMap::new();
        let (documents, asset_files) =
            flatten_bundle_outputs(virtual_fs, &assets, &spine, TypstFormat::Html, &meta);

        assert_eq!(documents.len(), 1, "the asset must not become a page");
        assert_eq!(documents[0].output_path, "index.html");
        assert_eq!(
            documents[0].title, "Index",
            "no DocumentMeta for this output falls back to vertebra's path-derived title"
        );
        assert_eq!(asset_files.len(), 1);
        assert_eq!(asset_files[0].0, "data/x.json");
        assert_eq!(asset_files[0].1.as_slice(), b"{}");
    }

    /// When a `DocumentMeta` exists for an output, it wins over the matching
    /// `Vertebra`'s path-derived title (and there is no `date` fallback at
    /// all) — the Typst-resolved value is the real authored one, which can
    /// differ from a filename-derived guess (e.g. a title set via an
    /// imported `#show:` template). The description/keywords/author fields
    /// come from `DocumentMeta` alone.
    #[test]
    fn test_flatten_bundle_outputs_prefers_document_meta_over_vertebra() {
        use crate::reticulate::spine::{SpineLayout, Vertebra, VirtualSpine};
        use typst::foundations::Bytes;
        use typst::model::DocumentInfo;
        use typst_syntax::VirtualPath;

        let spine = VirtualSpine {
            vertebrae: vec![Vertebra {
                rel_path: "content/index.typ".into(),
                output_path: "index.html".into(),
                handle: "index".into(),
                extra_handles: vec![],
                emit_handle: true,
                title: "Fallback Title".into(),
                source: String::new(),
                synthesized: false,
            }],
            layout: SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            },
            tree: vec![],
            title: None,
            vertebra_prelude: None,
            marrow: Vec::new(),
            marrow_prologue: Vec::new(),
        };

        let mut virtual_fs = typst_bundle::VirtualFs::default();
        virtual_fs.insert(
            VirtualPath::new("index.html").expect("valid virtual path"),
            Bytes::new(b"<html></html>".to_vec()),
        );

        let info = DocumentInfo {
            title: Some("Real Title".into()),
            author: vec!["Ada Lovelace".into()],
            description: Some("A description".into()),
            keywords: vec!["foo".into()],
            ..Default::default()
        };
        let meta = HashMap::from([("index.html".to_string(), DocumentMeta::new(info))]);

        let (documents, _asset_files) = flatten_bundle_outputs(
            virtual_fs,
            &HashSet::new(),
            &spine,
            TypstFormat::Html,
            &meta,
        );

        assert_eq!(documents.len(), 1);
        assert_eq!(documents[0].title, "Real Title");
        assert_eq!(documents[0].author, vec!["Ada Lovelace".to_string()]);
        assert_eq!(documents[0].description.as_deref(), Some("A description"));
        assert_eq!(documents[0].keywords, vec!["foo".to_string()]);
    }

    /// End-to-end: a vertebra whose title is set only via an imported
    /// `#show: book` template (the shape `docs/limitations.md` and
    /// `../rheo-tests/cases/metadata_template_title` describe) gets its real
    /// authored title through the full `Build::run` pipeline — not the
    /// filename-derived fallback the pre-compile AST scan is stuck with.
    #[test]
    fn test_run_resolves_title_from_imported_template_via_document_info() {
        use crate::project::ProjectConfig;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();

        std::fs::write(
            root.join("template.typ"),
            "#let book(doc) = {\n  set document(title: [Templated Title From Book])\n  doc\n}\n",
        )
        .expect("write template.typ");
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(
            root.join("content/templated.typ"),
            "#import \"/template.typ\": book\n#show: book\n\n= Templated Chapter\n",
        )
        .expect("write content/templated.typ");

        let project = ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                ..Default::default()
            },
            typ_files: vec![root.join("content/templated.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        };

        assert_eq!(
            run_capturing(project).title("templated.html"),
            "Templated Title From Book",
            "CastVertebra.title should be Typst's resolved DocumentInfo.title, \
             not the AST scan's filename-derived fallback"
        );
    }

    /// The dev-server in-memory path hands every compiled page to the serving
    /// format's [`LiveReload`], with no CSS/JS asset and no `.rheo/head.html`
    /// fragment in play — so a format that only hoists still gets its hoist.
    #[test]
    fn test_compile_for_watch_hoists_rheo_head_without_assets() {
        use crate::plugins::{LiveReload, ServedPage};
        use crate::project::ProjectConfig;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(
            root.join("content/a.typ"),
            "= Page A\n#html.elem(\"rheo-head\", html.elem(\"meta\", attrs: (name: \"x\", content: \"y\")))\n",
        )
        .expect("write content/a.typ");

        let project = ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                ..Default::default()
            },
            typ_files: vec![root.join("content/a.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        };

        struct HoistOnly;
        impl FormatPlugin for HoistOnly {
            fn name(&self) -> &'static str {
                "html"
            }
            fn live_reload(&self) -> Option<&dyn LiveReload> {
                Some(self)
            }
            fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
                Ok(())
            }
        }
        impl LiveReload for HoistOnly {
            fn rewrite_page(&self, page: &ServedPage<'_>) -> Result<Option<String>> {
                crate::html_dom::HtmlDom::apply_head_mutations(page.text, &[], &[], None)
            }
        }

        let plugin: Box<dyn FormatPlugin> = Box::new(HoistOnly);
        let build =
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare build");
        let vfs = build
            .compile_for_watch()
            .expect("compile_for_watch")
            .expect("a live-reload format was selected");

        let (_, bytes) = vfs
            .iter()
            .find(|(p, _)| p.get_with_slash().ends_with("a.html"))
            .expect("a.html present");
        let html = String::from_utf8_lossy(bytes.as_slice());
        assert!(!html.contains("rheo-head"), "wrapper not removed:\n{html}");
        let head_end = html.find("</head>").expect("has head");
        let meta_pos = html.find("name=\"x\"").expect("meta present");
        assert!(meta_pos < head_end, "meta not hoisted into head:\n{html}");
    }

    /// A format with no live-reload capability is never compiled for the dev
    /// server, whatever it is called.
    #[test]
    fn test_compile_for_watch_skips_formats_without_the_capability() {
        use crate::project::ProjectConfig;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(root.join("content/a.typ"), "= Page A\n").expect("write content/a.typ");

        let project = ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                ..Default::default()
            },
            typ_files: vec![root.join("content/a.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        };

        struct NamedHtmlNoCapability;
        impl FormatPlugin for NamedHtmlNoCapability {
            fn name(&self) -> &'static str {
                "html"
            }
            fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
                Ok(())
            }
        }

        let plugin: Box<dyn FormatPlugin> = Box::new(NamedHtmlNoCapability);
        let build =
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare build");
        assert!(
            build
                .compile_for_watch()
                .expect("compile_for_watch")
                .is_none(),
            "the plugin's name must not select it for the dev server"
        );
    }

    /// A `path`-backed package with no `[tool.rheo.*]` assets at all still gets
    /// its directory watched — unlike a repository ref or a release, its tree
    /// can change while the watch is running, so watch coverage cannot be
    /// gated on whether the package happens to declare an asset block.
    #[test]
    fn test_watch_asset_spec_watches_path_backed_package_without_assets() {
        use crate::config::{NamespaceEntry, NamespaceSource, PathSource};
        use crate::project::ProjectConfig;

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(
            root.join("content/index.typ"),
            "#import \"@demo/thing:0.1.0\": greet\n#greet()\n",
        )
        .expect("write content/index.typ");

        let pkg_dir = root.join("pkgs/thing/0.1.0");
        std::fs::create_dir_all(pkg_dir.join("src")).expect("create package dir");
        std::fs::write(
            pkg_dir.join("typst.toml"),
            "[package]\nname = \"thing\"\nversion = \"0.1.0\"\nentrypoint = \"src/lib.typ\"\n",
        )
        .expect("write typst.toml");
        std::fs::write(pkg_dir.join("src/lib.typ"), "#let greet() = [Hi]\n")
            .expect("write lib.typ");

        let project = ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                packages: HashMap::from([(
                    "demo".to_string(),
                    NamespaceEntry::new(
                        NamespaceSource::Path(PathSource {
                            root: root.join("pkgs"),
                            subdir: String::new(),
                        }),
                        None,
                    ),
                )]),
                ..Default::default()
            },
            typ_files: vec![root.join("content/index.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        };

        struct HtmlNoAssets;
        impl FormatPlugin for HtmlNoAssets {
            fn name(&self) -> &'static str {
                "html"
            }
            fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
                Ok(())
            }
        }

        let plugin: Box<dyn FormatPlugin> = Box::new(HtmlNoAssets);
        let build =
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare build");

        let spec = build.watch_asset_spec();
        let expected = pkg_dir.canonicalize().unwrap_or(pkg_dir);
        assert!(
            spec.package_roots().contains(&expected),
            "expected {expected:?} in package_roots, got {:?}",
            spec.package_roots()
        );
    }

    /// A one-vertebra project with a `*bold text*` paragraph and a marrow
    /// `#show strong` rule, shared by the epilogue/prologue end-to-end tests
    /// below. Only the bare marrow's position differs between them.
    fn build_show_rule_project(
        root: &Path,
        position: crate::config::MarrowPosition,
    ) -> ProjectConfig {
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(
            root.join("content/index.typ"),
            "= Index\n\nThis has *bold text*.\n",
        )
        .expect("write content/index.typ");
        std::fs::write(
            root.join("content/.marrow.typ"),
            "#show strong: it => [TOUCHED]\n",
        )
        .expect("write marrow");

        ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                marrow: Some(crate::config::MarrowConfig {
                    file: None,
                    position,
                }),
                ..Default::default()
            },
            typ_files: vec![root.join("content/index.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        }
    }

    /// End-to-end: with the default (epilogue) position, a `#show` rule in
    /// marrow is scoped to marrow's own output only — it must not reach a
    /// vertebra that already exists (marrow is spliced after every document).
    /// This is the byte-identical-by-default guarantee: an unconfigured
    /// project's `*bold text*` still renders as `<strong>`.
    #[test]
    fn test_run_default_marrow_epilogue_does_not_reach_pre_existing_vertebra() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = build_show_rule_project(dir.path(), crate::config::MarrowPosition::Epilogue);

        let html = run_capturing(project).html("index.html");
        assert!(
            html.contains("bold text"),
            "epilogue marrow must not reach a pre-existing vertebra, got:\n{html}"
        );
    }

    /// End-to-end: with `[marrow] position = "prologue"`, the same `#show` rule
    /// is spliced BEFORE every document, so it reaches the pre-existing vertebra.
    #[test]
    fn test_run_dot_marrow_as_prologue_reaches_pre_existing_vertebra() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = build_show_rule_project(dir.path(), crate::config::MarrowPosition::Prologue);

        let html = run_capturing(project).html("index.html");
        assert!(
            html.contains("TOUCHED"),
            "[marrow] position = \"prologue\" should let #show reach the pre-existing vertebra, got:\n{html}"
        );
        assert!(!html.contains("bold text"));
    }

    /// `.marrow.prologue.typ` takes the prologue position on its own merits, and
    /// its presence sends the bare `.marrow.typ` to neither position — even with
    /// `[marrow] position` left at its default.
    #[test]
    fn test_run_explicit_marrow_prologue_outranks_bare_marrow() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = build_show_rule_project(dir.path(), crate::config::MarrowPosition::Epilogue);
        std::fs::write(
            dir.path().join("content").join(crate::MARROW_PROLOGUE_FILE),
            "#show strong: it => [TOUCHED]\n",
        )
        .expect("write prologue marrow");

        let html = run_capturing(project).html("index.html");
        assert!(html.contains("TOUCHED"), "got:\n{html}");
        assert!(!html.contains("bold text"));
    }

    #[test]
    fn test_determine_formats_cli_flags_override_config() {
        let all = fake_all();
        let formats = determine_formats(vec!["pdf".into()], &["html".into()], &all);
        assert_eq!(formats, vec!["pdf".to_string()]);
    }

    #[test]
    fn test_determine_formats_uses_config_defaults_when_no_flags() {
        let all = fake_all();
        let formats = determine_formats(vec![], &["html".into()], &all);
        assert_eq!(formats, vec!["html".to_string()]);
    }

    #[test]
    fn test_determine_formats_falls_back_to_all_when_empty() {
        let all = fake_all();
        let formats = determine_formats(vec![], &[], &all);
        assert_eq!(formats, plugin_names(&all));
    }

    #[test]
    fn test_plugins_for_formats_filters() {
        let all = fake_all();
        let selected = plugins_for_formats(&["pdf".into(), "epub".into()], all);
        let names: Vec<&str> = selected.iter().map(|p| p.name()).collect();
        assert_eq!(names, vec!["pdf", "epub"]);
    }

    #[test]
    fn test_rebuild_trace_filename_numbers_and_pads() {
        assert_eq!(rebuild_trace_filename(0, false), "rebuild-000.json");
        assert_eq!(rebuild_trace_filename(1, false), "rebuild-001.json");
        assert_eq!(rebuild_trace_filename(23, false), "rebuild-023.json");
    }

    #[test]
    fn test_rebuild_trace_filename_devserver_suffix_shares_the_number() {
        assert_eq!(
            rebuild_trace_filename(0, true),
            "rebuild-000-devserver.json"
        );
        assert_eq!(
            rebuild_trace_filename(1, true),
            "rebuild-001-devserver.json"
        );
    }

    /// Builds a two-vertebra project (`content/a.typ`, `content/b.typ`) ready
    /// to run through `Build::prepare(..).run()`, for the ligaments harvest
    /// end-to-end tests below.
    fn build_ligaments_project(root: &Path) -> crate::project::ProjectConfig {
        use crate::project::ProjectConfig;

        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(
            root.join("content/a.typ"),
            "#import \"/typ/rheo.typ\": rheo-ligament-attach, rheo-ligament-bind\n\
             #rheo-ligament-attach(\"tag:post\", [A])\n\
             #rheo-ligament-bind(\"tag:post\")\n\
             = A\n",
        )
        .expect("write content/a.typ");
        std::fs::write(
            root.join("content/b.typ"),
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"tag:post\", [B])\n\
             = B\n",
        )
        .expect("write content/b.typ");

        ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                ..Default::default()
            },
            typ_files: vec![root.join("content/a.typ"), root.join("content/b.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        }
    }

    /// End-to-end: two vertebrae emitting a mix of `rheo-ligament-attach`/
    /// `rheo-ligament-bind` calls harvest into a `Ligaments` that groups
    /// attaches and binds correctly per page — including `tag:post`,
    /// attached by both `a` and `b` (a key may be attached by more than one
    /// vertebra; see [`VertebraLigaments`]'s one-to-many relation note).
    #[test]
    fn test_harvest_ligaments_groups_attaches_and_binds_per_page() {
        let dir = tempfile::tempdir().expect("tempdir");
        let project = build_ligaments_project(dir.path());

        let build =
            Build::prepare(project, fake_all(), BuildOptions::default()).expect("prepare build");
        build.run().expect("run build");
        let index = build.ligaments();

        // Every OnePerVertebra page also attaches its own `rheo-meta:<handle>`
        // ligament, dogfooding the beacon dict for the metadata-fallback path
        // (see `crates/core/src/typ/metadata.typ`'s `rheo-metadata-impl`) —
        // filtered out here since this test is about the project's OWN
        // package-minted key, not rheo's own.
        let a = index
            .per_page
            .get(&Handle::new("a"))
            .expect("page a harvested");
        assert_eq!(
            a.attaches
                .iter()
                .map(|(k, _)| k.as_str())
                .filter(|k| *k != "rheo-meta:a")
                .collect::<Vec<_>>(),
            vec!["tag:post"]
        );
        assert!(a.binds.contains("tag:post"));

        let b = index
            .per_page
            .get(&Handle::new("b"))
            .expect("page b harvested");
        assert_eq!(
            b.attaches
                .iter()
                .map(|(k, _)| k.as_str())
                .filter(|k| *k != "rheo-meta:b")
                .collect::<Vec<_>>(),
            vec!["tag:post"]
        );
        assert!(b.binds.is_empty());
    }

    /// `Ligaments::by_key` lists each key's `(page, value)` pairs in
    /// ascending handle order, so two `Ligaments` built from the same pages
    /// but inserted into `per_page` (a `HashMap`) in different orders still
    /// produce an equal — and equally hashed — value. A `HashMap` may
    /// happen to iterate both in the same order regardless, so this also
    /// asserts the shared key's pairs come out in ascending-handle order
    /// directly: that assertion is what actually fails without the sort in
    /// `by_key`.
    #[test]
    fn auto_narrow_blocks_bound_pages_until_an_edit_leaves_attaches_unchanged() {
        fn ligaments(x_value: &str) -> Ligaments {
            let mut lig = Ligaments::default();
            lig.per_page.insert(
                Handle::new("x"),
                VertebraLigaments {
                    attaches: vec![("kx".into(), Value::Str(x_value.into()))],
                    binds: Default::default(),
                },
            );
            lig.per_page.insert(
                Handle::new("y"),
                VertebraLigaments {
                    attaches: vec![],
                    binds: ["kx".to_string()].into(),
                },
            );
            lig.per_page.insert(
                Handle::new("post"),
                VertebraLigaments {
                    attaches: vec![("kp".into(), Value::Str("p".into()))],
                    binds: Default::default(),
                },
            );
            lig
        }
        let x: HashSet<Handle> = [Handle::new("x")].into();
        let post: HashSet<Handle> = [Handle::new("post")].into();
        let (v1, v2) = (ligaments("x1"), ligaments("x2"));
        let mut auto = AutoNarrow::default();

        assert_eq!(auto.blocker(&post, &v1), None);
        let reason = auto.blocker(&x, &v1).expect("no history blocks");
        assert!(reason.contains("no edit history"), "{reason}");

        auto.record(&x, &v1, &v1);
        assert!(!auto.last_edit_changed_attaches[&Handle::new("x")]);
        assert_eq!(auto.blocker(&x, &v1), None);

        auto.record(&x, &v1, &v2);
        assert!(auto.last_edit_changed_attaches[&Handle::new("x")]);
        let reason = auto.blocker(&x, &v2).expect("changed attaches block");
        assert!(reason.contains("last edit changed them"), "{reason}");
    }

    #[test]
    fn by_key_is_independent_of_insertion_order() {
        fn vertebra(key: &str, value: &str) -> VertebraLigaments {
            VertebraLigaments {
                attaches: vec![(key.to_string(), Value::Str(value.into()))],
                binds: Default::default(),
            }
        }

        let pages = [
            (Handle::new("a"), vertebra("tag:post", "A")),
            (Handle::new("b"), vertebra("tag:post", "B")),
            (Handle::new("c"), vertebra("tag:other", "C")),
        ];

        let mut forward = Ligaments::default();
        for (handle, vertebra) in pages.iter().cloned() {
            forward.per_page.insert(handle, vertebra);
        }

        let mut reverse = Ligaments::default();
        for (handle, vertebra) in pages.iter().rev().cloned() {
            reverse.per_page.insert(handle, vertebra);
        }

        let (a, b) = (forward.by_key(), reverse.by_key());
        assert_eq!(a, b);
        assert_eq!(typst::utils::hash128(&a), typst::utils::hash128(&b));

        let pages_in_order: Vec<String> = a["tag:post"]
            .iter()
            .map(|pair| {
                let Value::Dict(pair) = pair else {
                    panic!("expected pair dict");
                };
                let Value::Str(page) = pair.get("page").expect("page key") else {
                    panic!("expected page str");
                };
                page.to_string()
            })
            .collect();
        assert_eq!(pages_in_order, vec!["a", "b"]);
    }

    /// Typst's `==` on a `context` element ignores its closure, so two bodies
    /// capturing different values compare equal while their hashes differ.
    #[test]
    fn diff_attach_keys_sees_changed_closure_capture() {
        use crate::world::{RheoWorld, WorldSpec};

        let tmp = tempfile::tempdir().expect("tempdir");
        let value_for = |captured: i64| {
            let main = format!(
                "#let captured = {captured}\n#document(\"a.html\", format: \"html\")[\n  \
                 #rheo-ligament-attach(\"k\", [#context {{ captured }}], page: \"a\")\n]\n"
            );
            let world = RheoWorld::new_for_bundle(
                tmp.path(),
                main,
                WorldSpec {
                    format_name: Some("html".to_string()),
                    ..Default::default()
                },
            )
            .expect("world");
            let bundle = world.compile_bundle().expect("compile");
            let known: HashSet<Handle> = [Handle::new("a")].into();
            let mut lig = Build::harvest(&bundle, &known).ligaments;
            lig.per_page
                .remove(&Handle::new("a"))
                .expect("page a")
                .attaches
        };
        let (old, new) = (value_for(1), value_for(2));
        assert_eq!(old[0].1, new[0].1, "Typst == ignores the closure capture");
        assert_eq!(
            Build::diff_attach_keys(&old, &new),
            HashSet::from(["k".to_string()])
        );
        assert!(Build::diff_attach_keys(&old, &old).is_empty());
    }

    /// A `context` body's closure captures `sys`, so its hash covers
    /// `sys.inputs`. Feeding a harvest back must not move that hash: the
    /// store hashes constant, which is what lets a page's own attach settle
    /// instead of changing on every compile.
    #[test]
    fn fed_back_closure_attach_hashes_stably() {
        use crate::world::{RheoWorld, WorldSpec};

        let tmp = tempfile::tempdir().expect("tempdir");
        let main = r#"
#document("a.html", format: "html")[
  #rheo-ligament-attach("k", [#context { target() }], page: "a")
]
"#;
        let known: HashSet<Handle> = [Handle::new("a")].into();
        let harvest = |fed: Option<Ligaments>| {
            let world = RheoWorld::new_for_bundle(
                tmp.path(),
                main.to_string(),
                WorldSpec {
                    format_name: Some("html".to_string()),
                    ligaments: fed,
                    ..Default::default()
                },
            )
            .expect("world");
            let bundle = world.compile_bundle().expect("compile");
            Build::harvest(&bundle, &known).ligaments
        };
        let hashes = |lig: &Ligaments| -> Vec<u128> {
            lig.per_page[&Handle::new("a")]
                .attaches
                .iter()
                .map(|(_, v)| typst::utils::hash128(v))
                .collect()
        };

        let first = harvest(None);
        assert_eq!(first.per_page[&Handle::new("a")].attaches.len(), 1);
        let second = harvest(Some(first.clone()));
        let third = harvest(Some(second.clone()));
        assert_eq!(hashes(&first), hashes(&second));
        assert_eq!(hashes(&second), hashes(&third));
    }
    /// A node whose `page` is missing is dropped silently — the harvest
    /// neither panics nor hard-errors, and the rest of the set is still
    /// usable. Hand-authoring the `<rheo-ligament:attach>` label directly is
    /// rejected at spine-build time (see
    /// `reserved_ligament_label_prefix_returns_error` in `reticulate::spine`),
    /// so the only legitimate way to reach a missing `page` is a call with no
    /// vertebra's handle yet on `state("rheo-handle")` to fall back to —
    /// marrow spliced as a *prologue* runs at bundle root before any
    /// vertebra's own `rheo-page-init`, so `state("rheo-handle").get()`
    /// there still reads its uninitialized default, `none`.
    #[test]
    fn test_harvest_ligaments_drops_node_with_missing_page() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(root.join("content/a.typ"), "= A\n").expect("write content/a.typ");
        std::fs::write(
            root.join("content/.marrow.typ"),
            "#rheo-ligament-attach(\"orphan\", [X])\n",
        )
        .expect("write marrow");

        let project = crate::project::ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                marrow: Some(crate::config::MarrowConfig {
                    file: None,
                    position: crate::config::MarrowPosition::Prologue,
                }),
                ..Default::default()
            },
            typ_files: vec![root.join("content/a.typ")],
            mode: ProjectMode::Directory,
            config_path: None,
        };

        let build =
            Build::prepare(project, fake_all(), BuildOptions::default()).expect("prepare build");
        build.run().expect("run build");
        let index = build.ligaments();

        // `a`'s own `rheo-meta:a` dogfooded ligament is expected here — only
        // the orphaned marrow-prologue attach (page `none`) must be dropped.
        let a = index
            .per_page
            .get(&Handle::new("a"))
            .expect("page a harvested its own rheo-meta ligament");
        assert_eq!(
            a.attaches
                .iter()
                .map(|(k, _)| k.as_str())
                .collect::<Vec<_>>(),
            vec!["rheo-meta:a"],
            "the missing-page node should be dropped, not attributed to any page: {:?}",
            index.per_page
        );
        assert_eq!(index.per_page.len(), 1);
    }

    // ── Single-vertebra compile under watch: dispatch table, fixpoint
    // propagation, bind-only no-propagation, and threshold fallback ────────

    /// A minimal two-vertebra `OnePerVertebra` spine with a vertebra prelude
    /// and a marrow epilogue, for [`Build::dispatch_decision`] unit tests.
    /// Vertebra sources are written to real files under `root` so
    /// `canonicalize()` resolves them the same way a real project's would.
    fn dispatch_test_spine(root: &Path) -> VirtualSpine {
        use crate::reticulate::spine::Vertebra;

        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(root.join("content/a.typ"), "= A\n").expect("write a.typ");
        std::fs::write(root.join("content/b.typ"), "= B\n").expect("write b.typ");
        std::fs::write(root.join("content/prelude.typ"), "").expect("write prelude");
        std::fs::write(root.join("content/.marrow.typ"), "").expect("write marrow");

        let vertebra = |name: &str| Vertebra {
            rel_path: format!("content/{name}.typ"),
            output_path: format!("{name}.html"),
            handle: Handle::new(name),
            extra_handles: vec![],
            emit_handle: true,
            title: name.to_string(),
            source: String::new(),
            synthesized: false,
        };
        VirtualSpine {
            vertebrae: vec![vertebra("a"), vertebra("b")],
            layout: SpineLayout::OnePerVertebra {
                ext: "html".into(),
                format: "html".into(),
            },
            tree: vec![],
            title: None,
            vertebra_prelude: Some(SpinePrelude {
                path: "content/prelude.typ".to_string(),
                text: String::new(),
            }),
            marrow: vec![MarrowSource {
                origin: "content/.marrow.typ".to_string(),
                text: String::new(),
            }],
            marrow_prologue: Vec::new(),
        }
    }

    /// Decision 2's full table: `[watch] narrow` disabled (the default)
    /// always falls back, whatever changed; with it enabled, a
    /// vertebra-source change with cached ligaments narrows to exactly that
    /// vertebra's handle, while a prelude, marrow, or non-vertebra change, a
    /// cold session, or a combined layout each still fall back to a full
    /// rebuild, naming why.
    #[test]
    fn dispatch_decision_table() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let spine = dispatch_test_spine(root);

        // narrow disabled (the default) -> full, regardless of everything else.
        match Build::dispatch_decision(&spine, &[root.join("content/b.typ")], root, true, false) {
            RebuildDecision::Full(reason) => {
                assert!(
                    reason.contains("not enabled") && reason.contains("narrow"),
                    "got: {reason}"
                );
            }
            RebuildDecision::Narrow(_) => panic!("narrow disabled must never narrow"),
        }

        // Vertebra source + warm + narrow enabled -> narrow to that one handle.
        match Build::dispatch_decision(&spine, &[root.join("content/b.typ")], root, true, true) {
            RebuildDecision::Narrow(handles) => {
                assert_eq!(handles, HashSet::from([Handle::new("b")]));
            }
            RebuildDecision::Full(reason) => panic!("expected narrow, got full: {reason}"),
        }

        // Cold session (no cached ligaments yet) -> full, whatever changed.
        match Build::dispatch_decision(&spine, &[root.join("content/b.typ")], root, false, true) {
            RebuildDecision::Full(reason) => assert!(
                reason.contains("first build") || reason.contains("cached"),
                "got: {reason}"
            ),
            RebuildDecision::Narrow(_) => panic!("a cold session must never narrow"),
        }

        // Spine prelude changed -> full, naming the prelude.
        match Build::dispatch_decision(
            &spine,
            &[root.join("content/prelude.typ")],
            root,
            true,
            true,
        ) {
            RebuildDecision::Full(reason) => assert!(reason.contains("prelude"), "got: {reason}"),
            RebuildDecision::Narrow(_) => panic!("a prelude change must never narrow"),
        }

        // Marrow changed -> full, naming marrow.
        match Build::dispatch_decision(
            &spine,
            &[root.join("content/.marrow.typ")],
            root,
            true,
            true,
        ) {
            RebuildDecision::Full(reason) => assert!(reason.contains("marrow"), "got: {reason}"),
            RebuildDecision::Narrow(_) => panic!("a marrow change must never narrow"),
        }

        // A non-vertebra file (rheo.toml, a stylesheet, package code) -> full.
        match Build::dispatch_decision(&spine, &[root.join("rheo.toml")], root, true, true) {
            RebuildDecision::Full(reason) => {
                assert!(reason.contains("non-vertebra"), "got: {reason}");
            }
            RebuildDecision::Narrow(_) => panic!("a non-vertebra change must never narrow"),
        }

        // A combined (e.g. PDF) layout never narrows, even for a vertebra change.
        let mut combined = dispatch_test_spine(root);
        combined.layout = SpineLayout::SingleCombined {
            output_name: "book.pdf".to_string(),
            format: "pdf".to_string(),
        };
        match Build::dispatch_decision(&combined, &[root.join("content/b.typ")], root, true, true) {
            RebuildDecision::Full(reason) => assert!(reason.contains("combined"), "got: {reason}"),
            RebuildDecision::Narrow(_) => panic!("a combined layout must never narrow"),
        }
    }

    /// Writes `root/content/<name>.typ` with `body`, for the narrowed-rebuild
    /// end-to-end tests below. Mirrors [`build_ligaments_project`] but for an
    /// arbitrary vertebra count.
    fn write_vertebra(root: &Path, name: &str, body: &str) {
        std::fs::create_dir_all(root.join("content")).expect("create content dir");
        std::fs::write(root.join(format!("content/{name}.typ")), body)
            .expect("write vertebra source");
    }

    /// `[watch] narrow = true` — these end-to-end tests exercise the
    /// narrowed path on purpose, unlike a real project's default-off config.
    fn ligaments_project(root: &Path, names: &[&str]) -> crate::project::ProjectConfig {
        crate::project::ProjectConfig {
            name: "test".to_string(),
            root: root.to_path_buf(),
            config: crate::RheoConfig {
                content_dir: Some("content".to_string()),
                formats: vec!["html".to_string()],
                watch: Some(crate::config::WatchConfig {
                    narrow: NarrowMode::On,
                    ..Default::default()
                }),
                ..Default::default()
            },
            typ_files: names
                .iter()
                .map(|n| root.join(format!("content/{n}.typ")))
                .collect(),
            mode: ProjectMode::Directory,
            config_path: None,
        }
    }

    /// `[html] image_assets` (default on) replaces an inlined base64 `src`
    /// with a `rheo-asset:` placeholder naming the image's project path;
    /// explicit `false` keeps the stock base64.
    #[test]
    fn image_assets_emits_placeholder_for_html() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "#image(\"img/a.svg\")\n");
        std::fs::create_dir_all(root.join("content/img")).expect("create img dir");
        std::fs::write(
            root.join("content/img/a.svg"),
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="2"></svg>"#,
        )
        .expect("write svg");

        let html_on = run_capturing(ligaments_project(root, &["a"])).html("a.html");
        assert!(
            html_on.contains(r#"src="rheo-asset:/content/img/a.svg""#),
            "got: {html_on}"
        );
        assert!(html_on.contains(r#"width="4""#), "got: {html_on}");
        assert!(!html_on.contains("data:image"), "got: {html_on}");

        let mut project_off = ligaments_project(root, &["a"]);
        project_off.config.plugin_sections.insert(
            "html".to_string(),
            crate::config::PluginSection {
                image_assets: false.into(),
                ..Default::default()
            },
        );
        let html_off = run_capturing(project_off).html("a.html");
        assert!(html_off.contains("data:image/svg+xml"), "got: {html_off}");
    }

    /// Invalidation (decision 4): `b` attaches `k`, `a` binds `k`; six filler
    /// vertebrae keep the spine large enough that `a`'s one dependent stays
    /// under decision 6's threshold. Editing `b`'s attached value recompiles
    /// `b`, finds `k` changed, and recompiles `a` in a second round — every
    /// filler vertebra is left alone.
    #[test]
    fn rebuild_propagates_through_a_changed_attach_to_its_binder() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= B\n",
        );
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        // Edit b's attached value.
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= B\n",
        );
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(count("a.html"), 2, "a must be recompiled as b's dependent");
        assert_eq!(count("b.html"), 2, "b itself must be recompiled");
        for filler in ["c", "d", "e", "f", "g", "h"] {
            assert_eq!(
                count(&format!("{filler}.html")),
                1,
                "{filler} must be untouched by the narrowed rebuild"
            );
        }
    }

    /// The dev server's in-memory compile reads sources from disk but writes no
    /// pages, so it must not overwrite the ligaments `run()` harvested: an edit
    /// landing between the two would read as already harvested, and its own
    /// rebuild would find `k` unchanged and leave `a` stale.
    #[test]
    fn compile_for_watch_keeps_run_s_ligaments() {
        use crate::plugins::{LiveReload, ServedPage};

        struct Live(Arc<Captured>);
        impl FormatPlugin for Live {
            fn name(&self) -> &'static str {
                "html"
            }
            fn live_reload(&self) -> Option<&dyn LiveReload> {
                Some(self)
            }
            fn compile(&self, ctx: PluginContext<'_>, outputs: &[CastVertebra]) -> Result<()> {
                CapturingPlugin(self.0.clone()).compile(ctx, outputs)
            }
        }
        impl LiveReload for Live {
            fn rewrite_page(&self, _page: &ServedPage<'_>) -> Result<Option<String>> {
                Ok(None)
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        let b = |v: &str| {
            format!(
                "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
                 #rheo-ligament-attach(\"k\", [{v}])\n= B\n"
            )
        };
        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(root, "b", &b("X"));
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(Live(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");
        let b_attaches = |l: Ligaments| l.per_page[&Handle::new("b")].attaches.clone();
        let harvested = b_attaches(build.ligaments());

        write_vertebra(root, "b", &b("Y"));
        build
            .compile_for_watch()
            .expect("compile_for_watch")
            .expect("a live-reload format was selected");
        assert!(
            Build::diff_attach_keys(&harvested, &b_attaches(build.ligaments())).is_empty(),
            "compile_for_watch overwrote run()'s ligaments"
        );

        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");
        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(count("a.html"), 2, "a must be recompiled as b's dependent");
    }

    /// A `k:*` bind is hit by a changed `k:one` attach; a bind on another
    /// prefix and the fillers stay at one compile.
    #[test]
    fn rebuild_prefix_bind_matches_by_prefix_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k:*\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k:one\", [X])\n= B\n",
        );
        write_vertebra(
            root,
            "d",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"other:*\")\n= D\n",
        );
        for filler in ["c", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k:one\", [Y])\n= B\n",
        );
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(count("a.html"), 2, "k:* binder must be recompiled");
        assert_eq!(count("b.html"), 2, "b itself must be recompiled");
        for untouched in ["c", "d", "e", "f", "g", "h"] {
            assert_eq!(
                count(&format!("{untouched}.html")),
                1,
                "{untouched} must be untouched"
            );
        }
    }

    struct WritingPlugin(Arc<Mutex<Option<PathBuf>>>);

    impl FormatPlugin for WritingPlugin {
        fn name(&self) -> &'static str {
            "html"
        }
        fn compile(&self, ctx: PluginContext<'_>, outputs: &[CastVertebra]) -> Result<()> {
            *self.0.lock().unwrap() = Some(ctx.output_dir.to_path_buf());
            for o in outputs {
                let dest = ctx.output_dir.join(&o.output_path);
                std::fs::create_dir_all(dest.parent().unwrap()).unwrap();
                std::fs::write(dest, o.bytes.as_slice()).unwrap();
            }
            Ok(())
        }
    }

    #[test]
    fn run_prunes_pages_of_a_deleted_vertebra() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        for name in ["a", "b", "c"] {
            write_vertebra(root, name, &format!("= {name}\n"));
        }
        let out = Arc::new(Mutex::new(None));
        let plugin: Box<dyn FormatPlugin> = Box::new(WritingPlugin(out.clone()));
        let build = Build::prepare(
            ligaments_project(root, &["a", "b", "c"]),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("first full build");

        let out_dir = out.lock().unwrap().clone().expect("plugin ran");
        for page in ["a.html", "b.html", "c.html"] {
            assert!(out_dir.join(page).exists(), "{page} written");
        }
        std::fs::write(out_dir.join("extra.txt"), "keep").unwrap();

        std::fs::remove_file(root.join("content/b.typ")).unwrap();
        build.run().expect("second full build");

        assert!(!out_dir.join("b.html").exists(), "b.html pruned");
        for kept in ["a.html", "c.html", "extra.txt"] {
            assert!(out_dir.join(kept).exists(), "{kept} survives");
        }
    }

    /// `x` and `y` bind each other's attached values. Editing `x` changes
    /// `kx` (round 1), which changes `ky` from `y` (round 2), which `x` binds
    /// and so recompiles in round 3 even though round 1 already compiled it.
    #[test]
    fn rebuild_recompiles_a_bind_cycle_until_it_settles() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["x", "y", "c", "d", "e", "f", "g", "h"];

        let x = |v: &str| {
            format!(
                "#import \"/typ/rheo.typ\": rheo-ligament-attach, rheo-ligament-bind, rheo-ligament-get\n\
                 = X\n\
                 #rheo-ligament-attach(\"kx\", \"{v}\")\n\
                 #rheo-ligament-bind(\"ky\")\n\
                 #context {{\n\
                 let live = query(label(\"rheo-ligament:attach\")).filter(m => m.value.key == \"ky\").map(m => m.value.value)\n\
                 let stored = rheo-ligament-get(\"ky\")\n\
                 let extra = if stored == none {{ () }} else {{ stored.map(p => p.value).filter(v => not live.contains(v)) }}\n\
                 [X sees: #(live + extra).join(\", \")]\n\
                 }}\n"
            )
        };
        write_vertebra(root, "x", &x("x1"));
        write_vertebra(
            root,
            "y",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach, rheo-ligament-bind, rheo-ligament-get\n\
             = Y\n\
             #rheo-ligament-bind(\"kx\")\n\
             #context {\n\
             let live = query(label(\"rheo-ligament:attach\")).filter(m => m.value.key == \"kx\").map(m => m.value.value)\n\
             let stored = rheo-ligament-get(\"kx\")\n\
             let extra = if stored == none { () } else { stored.map(p => p.value).filter(v => not live.contains(v)) }\n\
             let vals = live + extra\n\
             rheo-ligament-attach(\"ky\", \"y-of-\" + if vals.len() > 0 { vals.first() } else { \"?\" })\n\
             }\n",
        );
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(root, "x", &x("x2"));
        build
            .rebuild(&[root.join("content/x.typ")])
            .expect("narrowed rebuild");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(
            count("x.html"),
            3,
            "x recompiles in round 3 for y's new key"
        );
        assert_eq!(count("y.html"), 2, "y recompiles once as x's dependent");
        for filler in ["c", "d", "e", "f", "g", "h"] {
            assert_eq!(count(&format!("{filler}.html")), 1, "{filler} untouched");
        }
    }

    /// A narrowed rebuild must report every relative output path it wrote,
    /// across all its rounds, so the watch server can drop exactly those
    /// from its in-memory `VirtualFs`. A full build leaves it `None`, and
    /// the field is drained on read.
    #[test]
    fn rebuild_narrowed_reports_written_outputs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= B\n",
        );
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "a full build reports no narrowed outputs"
        );

        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= B\n",
        );
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");

        let written = build
            .take_narrowed_outputs()
            .expect("a narrowed rebuild reports its written outputs");
        assert!(written.contains(&"b.html".to_string()), "{written:?}");
        assert!(written.contains(&"a.html".to_string()), "{written:?}");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "the field is drained on read"
        );
    }

    /// A rebuild that falls back to a full build (here: a non-vertebra path
    /// in the change set) must leave `narrowed_outputs` `None`, so the watch
    /// loop takes the ordinary dev-server recompile path.
    #[test]
    fn rebuild_full_fallback_reports_no_outputs() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b"];

        write_vertebra(root, "a", "= A\n");
        write_vertebra(root, "b", "= B\n");

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        build
            .rebuild(&[root.join("not-a-vertebra.txt")])
            .expect("falls back to a full rebuild");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "a full fallback must leave no narrowed outputs"
        );
    }

    /// `rebuild_observed` calls `on_round` once per narrowed round, and never
    /// on the full path.
    #[test]
    fn rebuild_observed_reports_each_round() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= B\n",
        );
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= B\n",
        );
        let mut rounds = 0usize;
        build
            .rebuild_observed(&[root.join("content/b.typ")], &mut |_| rounds += 1)
            .expect("narrowed rebuild");
        assert_eq!(rounds, 2, "one callback per narrowed round");

        let mut full_rounds = 0usize;
        build
            .rebuild_observed(&[root.join("not-a-vertebra.txt")], &mut |_| {
                full_rounds += 1
            })
            .expect("falls back to a full rebuild");
        assert_eq!(full_rounds, 0, "the full path never calls on_round");
    }

    /// A watch change set whose bytes are identical to the last seen skips
    /// the rebuild; changed, deleted and first-seen paths rebuild.
    #[test]
    fn rebuild_skips_byte_identical_change_sets() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }
        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        let a = root.join("content/a.typ");
        let rebuilds = |paths: &[PathBuf]| {
            build.rebuild(paths).expect("rebuild");
            !build.rebuild_skipped()
        };
        assert!(
            rebuilds(std::slice::from_ref(&a)),
            "first sighting rebuilds"
        );
        assert!(
            !rebuilds(std::slice::from_ref(&a)),
            "identical re-save is skipped"
        );
        write_vertebra(root, "a", "= a changed\n");
        assert!(rebuilds(std::slice::from_ref(&a)), "changed bytes rebuild");
        assert!(!rebuilds(std::slice::from_ref(&a)), "then identical skips");
        std::fs::remove_file(&a).expect("delete");
        assert!(rebuilds(std::slice::from_ref(&a)), "deleted path rebuilds");
        assert!(rebuilds(&[]), "empty set still means a full run");
    }

    /// A rebuild that fails must not leave its bytes marked seen, or the next
    /// identical save is skipped and the failure never re-shown.
    #[test]
    fn rebuild_after_a_failure_is_not_skipped() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }
        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        let a = root.join("content/a.typ");
        write_vertebra(root, "a", "#panic(\"x\")\n");
        let failed = build
            .rebuild(std::slice::from_ref(&a))
            .map_or(true, |r| r.has_failures());
        assert!(failed, "the broken page fails the rebuild");
        let _ = build.rebuild(std::slice::from_ref(&a));
        assert!(
            !build.rebuild_skipped(),
            "unchanged bytes retry after a failure"
        );
    }

    /// typst-html puts the equation CSS on every page of a compile with math
    /// anywhere; a narrowed rebuild of a math-free page must keep it.
    #[test]
    fn narrowed_rebuild_keeps_equation_css() {
        struct Writing;
        impl FormatPlugin for Writing {
            fn name(&self) -> &'static str {
                "html"
            }
            fn compile(&self, ctx: PluginContext<'_>, outputs: &[CastVertebra]) -> Result<()> {
                for o in outputs {
                    std::fs::write(ctx.output_dir.join(&o.output_path), o.bytes.as_slice())
                        .expect("write page");
                }
                Ok(())
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        write_vertebra(root, "a", "= A\n$ x^2 + y^2 $\n");
        for n in &names[1..] {
            write_vertebra(root, n, &format!("= {n}\n"));
        }
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![Box::new(Writing) as Box<dyn FormatPlugin>],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");
        let page = |n: &str| {
            let path = root.join(format!("build/html/{n}.html"));
            std::fs::read_to_string(path).expect("read page")
        };
        assert_eq!(page("b").matches("/* Alignment */").count(), 1);

        write_vertebra(root, "b", "= B2\n");
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");
        assert_eq!(
            build.take_narrowed_outputs(),
            Some(vec!["b.html".to_string()]),
            "rebuild must have narrowed"
        );
        let b = page("b");
        assert!(b.contains("B2"), "b.html was rewritten");
        assert_eq!(b.matches("/* Alignment */").count(), 1);
    }

    /// A plugin that assembles one artifact from the whole spine sends even an
    /// otherwise-narrowable rebuild down the full path.
    #[test]
    fn rebuild_whole_spine_plugin_forces_full_path() {
        struct Assembling;
        impl FormatPlugin for Assembling {
            fn name(&self) -> &'static str {
                "html"
            }
            fn assembles_whole_spine(&self) -> bool {
                true
            }
            fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
                Ok(())
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }

        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![Box::new(Assembling) as Box<dyn FormatPlugin>],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(root, "b", "= B2\n");
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("rebuild");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "a whole-spine plugin must take the full path"
        );
    }

    /// A page added to the spine stales every other page's `rheo-context()`,
    /// so the rebuild goes full rather than narrowing to the new page.
    #[test]
    fn rebuild_new_vertebra_forces_full_path() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }

        let captured = Arc::new(Captured::default());
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![Box::new(CapturingPlugin(captured.clone())) as Box<dyn FormatPlugin>],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(root, "z", "= Z\n");
        build
            .rebuild(&[root.join("content/z.typ")])
            .expect("rebuild");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "a new page must go full"
        );
        captured.title("z.html");
    }

    /// A page added between `run()` and the dev server's `compile_for_watch()`
    /// (an edit landing in watch startup's window) is not on disk yet, so the
    /// rebuild its event triggers must still see the spine as changed and go
    /// full; `compile_for_watch` must not record its spine as the one built.
    #[test]
    fn rebuild_new_vertebra_after_compile_for_watch_forces_full_path() {
        use crate::plugins::{LiveReload, ServedPage};

        struct Live;
        impl FormatPlugin for Live {
            fn name(&self) -> &'static str {
                "html"
            }
            fn live_reload(&self) -> Option<&dyn LiveReload> {
                Some(self)
            }
            fn compile(&self, _ctx: PluginContext<'_>, _outputs: &[CastVertebra]) -> Result<()> {
                Ok(())
            }
        }
        impl LiveReload for Live {
            fn rewrite_page(&self, _page: &ServedPage<'_>) -> Result<Option<String>> {
                Ok(None)
            }
        }

        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }

        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![Box::new(Live) as Box<dyn FormatPlugin>],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(root, "z", "= Z\n");
        build
            .compile_for_watch()
            .expect("compile_for_watch")
            .expect("a live-reload format was selected");
        build
            .rebuild(&[root.join("content/z.typ")])
            .expect("rebuild");

        assert_eq!(
            build.take_narrowed_outputs(),
            None,
            "a page not yet built to disk must go full, whatever the dev server compiled"
        );
    }

    /// A narrowed round feeds the whole cached ligaments, the pages it
    /// compiles included, so the fed value does not depend on which pages
    /// compile. Page `b` attaches `k`; page `a` binds `k`. After editing `b`'s
    /// attach value and rebuilding, round 1 compiles `b`, then round 2
    /// compiles `a` with round 1's harvest fed. The feed left in
    /// `incoming_ligaments` must contain `b`'s new value AND `a`'s own entry
    /// from `cached`.
    #[test]
    fn rebuild_round_feed_includes_the_recompiled_pages_own_ligaments() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= B\n",
        );
        for filler in ["c", "d"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        // Edit b's attached value.
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= B\n",
        );
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");

        // After the narrowed rebuild, incoming_ligaments should contain round
        // 2's feed (compiled for a, the binder). It must contain b's new value
        // and a's own cached entry.
        let ligaments = build
            .incoming_ligaments
            .lock()
            .clone()
            .expect("ligaments must be populated after rebuild");

        let a_handle = Handle::new("a");
        let b_handle = Handle::new("b");

        // a is compiled in round 2 yet stays in the feed.
        assert!(
            ligaments.per_page.contains_key(&a_handle),
            "a must appear in round 2's fed ligaments"
        );

        // b must be in the feed with its new value.
        assert!(
            ligaments.per_page.contains_key(&b_handle),
            "b must appear in round 2's fed ligaments"
        );
        let b_lig = &ligaments.per_page[&b_handle];
        let k_values: Vec<_> = b_lig
            .attaches
            .iter()
            .filter(|(key, _)| key == "k")
            .map(|(_, v)| v)
            .collect();
        assert_eq!(k_values.len(), 1, "b must have exactly one attach for k");
        assert_eq!(
            k_values[0].repr(),
            "[Y]",
            "b's k value must be the new value [Y]"
        );
    }

    /// Bind-only (decision 5): editing `a` to add a NEW bind, with its own
    /// attached set unchanged, must recompile only `a` — never `b`, even
    /// though `b` attaches the very key `a` newly binds to.
    #[test]
    fn rebuild_bind_only_edit_propagates_nothing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c"];

        write_vertebra(root, "a", "= A\n");
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"tag:post\", [X])\n= B\n",
        );
        write_vertebra(root, "c", "= C\n");

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        // a gains a bind to a key it never attaches to; its own attach set
        // (empty) is unchanged.
        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n\
             #rheo-ligament-bind(\"tag:post\")\n= A\n",
        );
        build
            .rebuild(&[root.join("content/a.typ")])
            .expect("narrowed rebuild");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(count("a.html"), 2, "a itself must be recompiled");
        assert_eq!(count("b.html"), 1, "a bind-only edit must not recompile b");
        assert_eq!(count("c.html"), 1, "c must be untouched");
    }

    /// Threshold fallback (decision 6): `src` attaches `k`; four of five
    /// other vertebrae bind it, crossing the `1/4` threshold
    /// (`floor(6 * 0.25) == 1`, and 4 dependents > 1). The whole rebuild
    /// must abandon the narrowed path for a full one — proven by `z`, which
    /// binds and attaches nothing, getting recompiled too (only a full
    /// rebuild would ever touch it).
    #[test]
    fn rebuild_falls_back_to_full_when_dependents_cross_the_threshold() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["src", "d1", "d2", "d3", "d4", "z"];

        write_vertebra(
            root,
            "src",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= Src\n",
        );
        for d in ["d1", "d2", "d3", "d4"] {
            write_vertebra(
                root,
                d,
                &format!(
                    "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= {d}\n"
                ),
            );
        }
        write_vertebra(root, "z", "= Z\n");

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(
            root,
            "src",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= Src\n",
        );
        build
            .rebuild(&[root.join("content/src.typ")])
            .expect("rebuild falling back to full");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(
            count("z.html"),
            2,
            "z is untouched by any narrowed path; a count of 2 proves a full rebuild ran"
        );
    }

    /// A three-page spine floors the threshold to zero; it is clamped to one,
    /// so a lone dependent still narrows. `z` stays at one write.
    #[test]
    fn rebuild_narrows_to_one_dependent_on_a_tiny_spine() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "src", "z"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "src",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= Src\n",
        );
        write_vertebra(root, "z", "= Z\n");

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        write_vertebra(
            root,
            "src",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= Src\n",
        );
        build
            .rebuild(&[root.join("content/src.typ")])
            .expect("narrowed rebuild");

        let count = |path: &str| {
            captured
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(p, _, _)| p == path)
                .count()
        };
        assert_eq!(count("src.html"), 2, "src itself must be recompiled");
        assert_eq!(count("a.html"), 2, "the lone dependent must be recompiled");
        assert_eq!(
            count("z.html"),
            1,
            "z must be untouched; 2 would mean a full rebuild"
        );
    }

    /// Full fallback (delete b's file): a narrowed rebuild populates
    /// `incoming_ligaments`, but a full rebuild (triggered when a non-vertebra
    /// file changes) must clear it so the full compile feeds no stale harvest
    /// into Typst.
    #[test]
    fn rebuild_full_fallback_clears_the_incoming_harvest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c", "d", "e", "f", "g", "h"];

        write_vertebra(
            root,
            "a",
            "#import \"/typ/rheo.typ\": rheo-ligament-bind\n#rheo-ligament-bind(\"k\")\n= A\n",
        );
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [X])\n= B\n",
        );
        for filler in ["c", "d", "e", "f", "g", "h"] {
            write_vertebra(root, filler, &format!("= {filler}\n"));
        }

        let captured = Arc::new(Captured::default());
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(captured.clone()));
        let build = Build::prepare(
            ligaments_project(root, &names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");

        // Edit b's attached value and run a narrowed rebuild to populate
        // incoming_ligaments.
        write_vertebra(
            root,
            "b",
            "#import \"/typ/rheo.typ\": rheo-ligament-attach\n\
             #rheo-ligament-attach(\"k\", [Y])\n= B\n",
        );
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("narrowed rebuild");

        // After the narrowed rebuild, incoming_ligaments should be populated.
        assert!(
            build.incoming_ligaments.lock().is_some(),
            "incoming_ligaments must be populated after a narrowed rebuild"
        );

        // Delete b's file and call rebuild. dispatch_decision will return
        // Full("non-vertebra file changed: ...") and rebuild will call run(),
        // which must clear incoming_ligaments.
        std::fs::remove_file(root.join("content/b.typ")).expect("delete b.typ");
        build
            .rebuild(&[root.join("content/b.typ")])
            .expect("full rebuild after deletion");

        // After the full fallback, incoming_ligaments must be cleared.
        assert!(
            build.incoming_ligaments.lock().is_none(),
            "incoming_ligaments must be cleared by Build::run"
        );

        // Also verify that b's handle is not in the ligaments.per_page map.
        let b_handle = Handle::new("b");
        let ligaments = build.ligaments.lock();
        assert!(
            !ligaments.per_page.contains_key(&b_handle),
            "b's handle must not be in ligaments.per_page after its deletion"
        );
    }

    /// A vertebra body that asks the fixture marrow below to mint
    /// `minted/<name>.html`, claiming it with `owner: <name>` when `owned`.
    fn minting_vertebra(name: &str, owned: bool) -> String {
        let owner = if owned {
            format!("\"{name}\"")
        } else {
            "none".to_string()
        };
        format!("= {name}\n#metadata((name: \"{name}\", owner: {owner})) <mint-me>\n")
    }

    /// Builds `names` with a marrow that mints one page per `<mint-me>` it
    /// finds, the way rookery mints a note page from its live registry: only
    /// a compiled vertebra's requests are visible, so a narrowed compile
    /// mints only its own vertebrae's pages. It also mints an unowned
    /// `minted/index.html` on every compile.
    fn minting_build(root: &Path, names: &[&str], out: Arc<Mutex<Option<PathBuf>>>) -> Build {
        std::fs::write(
            root.join("content/.marrow.typ"),
            "#import \"/typ/rheo.typ\": rheo-document\n\
             #context {\n\
               for m in query(<mint-me>) {\n\
                 rheo-document(\"minted/\" + m.value.name + \".html\", owner: m.value.owner)[minted]\n\
               }\n\
               rheo-document(\"minted/index.html\")[index]\n\
             }\n",
        )
        .expect("write marrow");
        let build = Build::prepare(
            ligaments_project(root, names),
            vec![Box::new(WritingPlugin(out)) as Box<dyn FormatPlugin>],
            BuildOptions::default(),
        )
        .expect("prepare build");
        build.run().expect("initial full build");
        build
    }

    /// A narrowed rebuild of `a` that no longer mints `a`'s owned page
    /// deletes it, and reports it for the dev server to forget. `b`'s owned
    /// page, which this compile does not emit, and the unowned index, which
    /// it does, both survive.
    #[test]
    fn rebuild_narrowed_prunes_a_page_its_owner_stopped_minting() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c"];
        write_vertebra(root, "a", &minting_vertebra("a", true));
        write_vertebra(root, "b", &minting_vertebra("b", true));
        write_vertebra(root, "c", "= c\n");
        let out = Arc::new(Mutex::new(None));
        let build = minting_build(root, &names, out);
        let page = |p: &str| root.join("build/html").join(p);
        assert!(page("minted/a.html").exists());
        assert!(page("minted/b.html").exists());

        write_vertebra(root, "a", "= a\n");
        build
            .rebuild(&[root.join("content/a.typ")])
            .expect("narrowed rebuild");

        assert!(
            build.take_narrowed_outputs().is_some(),
            "the rebuild must take the narrowed path"
        );
        assert_eq!(build.take_narrowed_pruned(), vec!["minted/a.html"]);
        assert!(!page("minted/a.html").exists(), "a's page must be pruned");
        assert!(
            page("minted/b.html").exists(),
            "b's page is owned outside the rebuild and must survive"
        );
        assert!(
            page("minted/index.html").exists(),
            "the unowned index must survive"
        );
        assert!(page("a.html").exists() && page("b.html").exists());
    }

    /// A page minted without `owner:` is never pruned by a narrowed rebuild,
    /// even when the vertebra that requested it stops requesting it: rheo
    /// cannot tell it from a page of an uncompiled vertebra.
    #[test]
    fn rebuild_narrowed_keeps_an_unowned_minted_page() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c"];
        write_vertebra(root, "a", &minting_vertebra("a", false));
        write_vertebra(root, "b", "= b\n");
        write_vertebra(root, "c", "= c\n");
        let out = Arc::new(Mutex::new(None));
        let build = minting_build(root, &names, out);
        let page = |p: &str| root.join("build/html").join(p);
        assert!(page("minted/a.html").exists());

        write_vertebra(root, "a", "= a\n");
        build
            .rebuild(&[root.join("content/a.typ")])
            .expect("narrowed rebuild");

        assert!(build.take_narrowed_outputs().is_some());
        assert!(build.take_narrowed_pruned().is_empty());
        assert!(page("minted/a.html").exists(), "unowned page must survive");
    }

    /// A page first minted by a narrowed rebuild enters `written_pages`, so
    /// the next full run prunes it once nothing mints it any more — whether
    /// or not it declared an owner.
    #[test]
    fn run_prunes_a_page_only_a_narrowed_rebuild_minted() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = ["a", "b", "c"];
        for n in names {
            write_vertebra(root, n, &format!("= {n}\n"));
        }
        let out = Arc::new(Mutex::new(None));
        let build = minting_build(root, &names, out);
        let page = |p: &str| root.join("build/html").join(p);
        assert!(!page("minted/a.html").exists());

        write_vertebra(root, "a", &minting_vertebra("a", false));
        build
            .rebuild(&[root.join("content/a.typ")])
            .expect("narrowed rebuild");
        assert!(build.take_narrowed_outputs().is_some());
        assert!(
            page("minted/a.html").exists(),
            "the narrowed round mints it"
        );

        write_vertebra(root, "a", "= a\n");
        build.run().expect("full build");
        assert!(
            !page("minted/a.html").exists(),
            "the full run must prune the page the narrowed rebuild minted"
        );
        assert!(page("minted/index.html").exists());
    }

    fn checked(
        root: &Path,
        names: &[&str],
        buffers: &[(&str, &str)],
    ) -> (DiagnosticReport, LabelIndex) {
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        Build::prepare(
            ligaments_project(root, names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build")
        .check(
            &buffers
                .iter()
                .map(|(rel, text)| (root.join(rel), text.to_string()))
                .collect(),
        )
        .expect("check")
    }

    fn errors_in((report, _): &(DiagnosticReport, LabelIndex)) -> Vec<String> {
        report
            .diagnostics()
            .iter()
            .filter(|d| d.severity == crate::diagnostics::Severity::Error)
            .map(|d| {
                d.span
                    .as_ref()
                    .map_or_else(String::new, |s| report.files()[s.file].name.clone())
            })
            .collect()
    }

    #[test]
    fn check_reports_an_error_in_a_buffered_vertebra() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        write_vertebra(root, "b", "= b\n");

        let report = checked(root, &["a", "b"], &[("content/a.typ", "#nope()\n")]);
        assert_eq!(errors_in(&report), ["content/a.typ"]);
        assert!(!root.join("build").exists(), "check must write nothing");
    }

    #[test]
    fn check_without_buffers_reads_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        write_vertebra(root, "b", "= b\n");

        assert!(errors_in(&checked(root, &["a", "b"], &[])).is_empty());
        assert!(!root.join("build").exists(), "check must write nothing");
    }

    #[test]
    fn check_reads_a_buffered_import() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "#import \"/lib.typ\": x\n#x\n");
        std::fs::write(root.join("lib.typ"), "#let x = 1\n").expect("write lib");

        assert!(errors_in(&checked(root, &["a"], &[])).is_empty());
        let report = checked(root, &["a"], &[("lib.typ", "#let x = nope\n")]);
        assert_eq!(errors_in(&report), ["lib.typ"]);
    }

    /// Typst stops evaluating at its first error, so of two broken pages only
    /// one is reported.
    #[test]
    fn check_of_two_broken_pages_reports_one_error() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "#nope-a()\n");
        write_vertebra(root, "b", "#nope-b()\n");

        assert_eq!(errors_in(&checked(root, &["a", "b"], &[])).len(), 1);
    }

    fn lsp_text(root: &Path, buffers: &[(&str, &str)]) -> String {
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let mut project = ligaments_project(root, &["a"]);
        project.config.spine = Some(crate::config::Spine {
            prelude: Some("prelude.typ".to_string()),
            ..Default::default()
        });
        Arc::new(
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare build"),
        )
        .synthesize_for_lsp(
            "html",
            "content/a.typ",
            &buffers
                .iter()
                .map(|(rel, text)| (root.join(rel), text.to_string()))
                .collect(),
        )
        .expect("synthesize")
        .text
    }

    #[test]
    fn synthesize_for_lsp_reads_a_buffered_prelude_and_page() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        std::fs::write(root.join("content/prelude.typ"), "#let on-disk = 1\n")
            .expect("write prelude");

        let disk = lsp_text(root, &[]);
        assert!(disk.contains("#let on-disk = 1") && !disk.contains("#let buffered"));

        let text = lsp_text(root, &[("content/prelude.typ", "#let buffered = 1\n")]);
        assert!(text.contains("#let buffered = 1") && !text.contains("on-disk"));

        let text = lsp_text(root, &[("content/a.typ", "= typed\n")]);
        assert!(text.contains("= typed") && !text.contains("= a\n"));
    }

    #[test]
    fn lsp_session_page_reads_a_buffered_prelude_without_re_preparing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        std::fs::write(root.join("content/prelude.typ"), "#let text-a = 1\n")
            .expect("write prelude");
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let mut project = ligaments_project(root, &["a"]);
        project.config.spine = Some(crate::config::Spine {
            prelude: Some("prelude.typ".to_string()),
            ..Default::default()
        });
        let build = Arc::new(
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare build"),
        );
        let session = build
            .lsp_session("html", &Buffers::default())
            .expect("session");

        let buffered: Buffers = [(root.join("content/prelude.typ"), "#let text-b = 1\n".into())]
            .into_iter()
            .collect();
        let text = session.page("content/a.typ", &buffered).expect("b").text;
        assert!(text.contains("text-b") && !text.contains("text-a"));
        let text = session
            .page("content/a.typ", &Buffers::default())
            .expect("a")
            .text;
        assert!(text.contains("text-a") && !text.contains("text-b"));
    }

    /// `RHEO_TIMING_ROOT=<project> RHEO_TIMING_PAGE=<project-relative page>`:
    /// a prelude-buffered page against a re-prepare, on a real project.
    #[test]
    #[ignore = "timing; needs RHEO_TIMING_ROOT"]
    fn lsp_session_buffered_prelude_page_beats_re_preparing() {
        let (Ok(root), Ok(page)) = (
            std::env::var("RHEO_TIMING_ROOT"),
            std::env::var("RHEO_TIMING_PAGE"),
        ) else {
            return;
        };
        let project =
            crate::project::ProjectConfig::from_path(Path::new(&root), None).expect("project");
        let root = project.root.clone();
        let rel = project
            .config
            .spine
            .as_ref()
            .and_then(|s| s.prelude.clone());
        let prelude = project
            .config
            .resolve_content_dir(&root)
            .unwrap_or_else(|| root.clone())
            .join(rel.expect("project sets a prelude"));
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Arc::new(
            Build::prepare(project, vec![plugin], BuildOptions::default()).expect("prepare"),
        );
        let none = Buffers::default();
        let t = std::time::Instant::now();
        let session = build.lsp_session("html", &none).expect("session");
        eprintln!("re-prepare: {:?}", t.elapsed());
        session.page(&page, &none).expect("warm");
        let text = std::fs::read_to_string(&prelude).expect("read prelude");
        for i in 0..5 {
            let buffers: Buffers = [(prelude.clone(), format!("{text}\n// {i}\n"))]
                .into_iter()
                .collect();
            let t = std::time::Instant::now();
            session.page(&page, &buffers).expect("buffered page");
            eprintln!("buffered page: {:?}", t.elapsed());
        }
    }

    #[test]
    fn lsp_session_serves_many_pages_and_sees_edits() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        write_vertebra(root, "b", "= b\n");
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Arc::new(
            Build::prepare(
                ligaments_project(root, &["a", "b"]),
                vec![plugin],
                BuildOptions::default(),
            )
            .expect("prepare build"),
        );
        let session = build
            .lsp_session("html", &Buffers::default())
            .expect("session");

        let none = Buffers::default();
        assert!(
            session
                .page("content/a.typ", &none)
                .expect("a")
                .text
                .contains("= a")
        );
        assert!(
            session
                .page("content/b.typ", &none)
                .expect("b")
                .text
                .contains("= b")
        );
        let edited: Buffers = [(root.join("content/a.typ"), "= typed\n".to_string())]
            .into_iter()
            .collect();
        let text = session.page("content/a.typ", &edited).expect("edited").text;
        assert!(text.contains("= typed") && !text.contains("= a\n"));
    }

    #[test]
    fn lsp_session_imports_and_serves_support_files_under_rheo_lsp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Arc::new(
            Build::prepare(
                ligaments_project(root, &["a"]),
                vec![plugin],
                BuildOptions::default(),
            )
            .expect("prepare build"),
        );
        let session = build
            .lsp_session("html", &Buffers::default())
            .expect("session");

        for path in ["content/a.typ", BUNDLE_MAIN_PATH] {
            let text = session.page(path, &Buffers::default()).expect(path).text;
            assert!(text.contains("\"/.rheo/lsp/typ/"), "{path}");
            assert!(!text.contains("\"/typ/"), "{path}");
        }

        let files = session.support_files().expect("support files");
        let paths: Vec<&str> = files.iter().map(|(p, _)| p.as_str()).collect();
        assert_eq!(
            paths,
            [".rheo/lsp/typ/metadata.typ", ".rheo/lsp/typ/rheo.typ"]
        );
        for (path, text) in &files {
            assert!(!text.contains("sys.inputs.at(\"rheo-context\""), "{path}");
            assert!(!text.contains("\"/typ/"), "{path}");
        }
        assert!(files[0].1.contains("#import \"/.rheo/lsp/typ/rheo.typ\""));
    }

    #[test]
    fn lsp_session_outlives_the_scope_that_built_it() {
        struct Server {
            session: LspSession,
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        let server = {
            let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
            let build = Arc::new(
                Build::prepare(
                    ligaments_project(root, &["a"]),
                    vec![plugin],
                    BuildOptions::default(),
                )
                .expect("prepare build"),
            );
            Server {
                session: build
                    .lsp_session("html", &Buffers::default())
                    .expect("session"),
            }
        };
        let text = server
            .session
            .page("content/a.typ", &Buffers::default())
            .expect("page")
            .text;
        assert!(text.contains("= a"));
    }

    #[test]
    #[ignore = "timing"]
    fn lsp_session_page_beats_one_shot_synthesis() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names: Vec<String> = (0..50).map(|i| format!("p{i}")).collect();
        for n in &names {
            write_vertebra(root, n, "= page\n");
        }
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Arc::new(
            Build::prepare(
                ligaments_project(root, &refs),
                vec![plugin],
                BuildOptions::default(),
            )
            .expect("prepare build"),
        );
        let none = Buffers::default();
        let session = build.lsp_session("html", &none).expect("session");
        session.page("content/p0.typ", &none).expect("warm");
        let n = 20;
        let t = std::time::Instant::now();
        for _ in 0..n {
            session.page("content/p0.typ", &none).expect("page");
        }
        let page = t.elapsed() / n;
        let t = std::time::Instant::now();
        for _ in 0..n {
            build
                .synthesize_for_lsp("html", "content/p0.typ", &none)
                .expect("one-shot");
        }
        let one_shot = t.elapsed() / n;
        eprintln!("page {page:?} vs synthesize_for_lsp {one_shot:?}");
        assert!(page < one_shot);
    }

    fn site_text(root: &Path, site: &crate::labels::LabelSite) -> String {
        std::fs::read_to_string(root.join(&site.file)).expect("read site")[site.range.clone()]
            .to_string()
    }

    #[test]
    fn check_indexes_a_literal_label_at_its_authored_span() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "Intro text.\n\n= Intro <intro>\n");

        let checked = checked(root, &["a"], &[]);
        let label = checked.1.get("intro").expect("indexed");
        let site = label.site.as_ref().expect("site");
        assert_eq!(site.file, Path::new("content/a.typ"));
        assert!(site_text(root, site).starts_with("= Intro"));
        assert_eq!(label.page.as_ref().map(Handle::as_str), Some("a"));
    }

    #[test]
    fn check_indexes_a_code_minted_label_at_the_authors_string() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(
            root.join("lib.typ"),
            "#let mk(id) = [#figure([], kind: \"x\", supplement: none)#label(\"ns:\" + id)]\n",
        )
        .expect("write lib");
        write_vertebra(root, "a", "#import \"/lib.typ\": mk\n#mk(\"beads\")\n");

        let checked = checked(root, &["a"], &[]);
        let site = checked.1.get("ns:beads").and_then(|l| l.site.as_ref());
        let site = site.expect("site");
        assert_eq!(site.file, Path::new("content/a.typ"));
        assert_eq!(site_text(root, site), "\"beads\"");
    }

    #[test]
    fn check_indexes_a_label_minted_from_an_authors_label_literal() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        std::fs::write(
            root.join("lib.typ"),
            "#let mk(l) = [#figure([], kind: \"x\", supplement: none)#label(\"ns:\" + str(l))]\n",
        )
        .expect("write lib");
        write_vertebra(root, "a", "#import \"/lib.typ\": mk\n#mk(<beads>)\n");

        let checked = checked(root, &["a"], &[]);
        let site = checked.1.get("ns:beads").and_then(|l| l.site.as_ref());
        let site = site.expect("site");
        assert_eq!(site.file, Path::new("content/a.typ"));
        assert_eq!(site_text(root, site), "<beads>");
    }

    #[test]
    fn check_indexes_a_page_handle_at_its_files_start() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");
        write_vertebra(root, "b", "= b\n#link(<a>)[a]\n");

        let checked = checked(root, &["a", "b"], &[]);
        let site = checked.1.get("a").and_then(|l| l.site.clone());
        assert_eq!(
            site,
            Some(crate::labels::LabelSite {
                file: "content/a.typ".into(),
                range: 0..0,
            })
        );
    }

    #[test]
    fn check_leaves_reserved_labels_out_of_the_index() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= a\n");

        let checked = checked(root, &["a"], &[]);
        assert!(checked.1.iter().next().is_some());
        assert!(
            checked
                .1
                .iter()
                .all(|l| !l.name.starts_with(crate::RESERVED_META_LABEL_PREFIX))
        );
    }

    #[test]
    fn check_of_a_broken_project_has_no_labels() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        write_vertebra(root, "a", "= A <a-head>\n#nope()\n");

        let checked = checked(root, &["a"], &[]);
        assert_eq!(errors_in(&checked), ["content/a.typ"]);
        assert_eq!(checked.1.iter().count(), 0);
    }

    const ATTACH: &str = "#import \"/typ/rheo.typ\": rheo-ligament-attach\n";
    const BIND: &str = "#import \"/typ/rheo.typ\": rheo-ligament-bind\n";

    /// `a` binds the key `b` attaches; six fillers neither.
    fn linked_project(root: &Path, b_value: &str) -> Vec<&'static str> {
        write_vertebra(
            root,
            "a",
            &format!("{BIND}#rheo-ligament-bind(\"k\")\n= A <a-head>\n"),
        );
        write_vertebra(
            root,
            "b",
            &format!("{ATTACH}#rheo-ligament-attach(\"k\", [{b_value}])\n= B <b-head>\n"),
        );
        let fillers = ["c", "d", "e", "f", "g", "h"];
        for filler in fillers {
            write_vertebra(root, filler, &format!("= {filler} <{filler}-head>\n"));
        }
        ["a", "b"].into_iter().chain(fillers).collect()
    }

    fn check_build(root: &Path, names: &[&str]) -> Build {
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        Build::prepare(
            ligaments_project(root, names),
            vec![plugin],
            BuildOptions::default(),
        )
        .expect("prepare build")
    }

    fn buffered(root: &Path, buffers: &[(&str, &str)]) -> Buffers {
        buffers
            .iter()
            .map(|(rel, text)| (root.join(rel), text.to_string()))
            .collect()
    }

    /// Diagnostics and labels as comparable text, order aside.
    fn shape((report, labels): &(DiagnosticReport, LabelIndex)) -> (Vec<String>, Vec<String>) {
        let mut diagnostics: Vec<String> = report
            .diagnostics()
            .iter()
            .map(|d| {
                let file = d.span.as_ref().map(|s| report.files()[s.file].name.clone());
                format!("{:?} {} {file:?}", d.severity, d.message)
            })
            .collect();
        let mut labels: Vec<String> = labels
            .iter()
            .map(|l| format!("{} {:?} {:?}", l.name, l.page, l.site))
            .collect();
        diagnostics.sort();
        labels.sort();
        (diagnostics, labels)
    }

    fn narrowed_handles(session: &CheckSession) -> Vec<String> {
        match session.last() {
            CheckPath::Narrowed { handles, .. } => {
                let mut handles: Vec<String> =
                    handles.iter().map(|h| h.as_str().to_string()).collect();
                handles.sort();
                handles
            }
            other => panic!("expected a narrowed check, got {other:?}"),
        }
    }

    /// The narrowed check of an edit reports what a full check of the same
    /// buffers does, diagnostics and labels both, while compiling only the
    /// edited page and the page binding what it attaches.
    #[test]
    fn narrowed_check_agrees_with_a_full_check() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = linked_project(root, "X");
        let build = check_build(root, &names);
        let mut session = CheckSession::default();

        build
            .check_in(&mut session, &Buffers::default())
            .expect("first check");
        assert!(matches!(session.last(), CheckPath::Full(_)));

        let edit =
            format!("{ATTACH}#rheo-ligament-attach(\"k\", [Y])\n= B <b-head>\n= More <b-more>\n");
        let buffers = buffered(root, &[("content/b.typ", &edit)]);
        let narrowed = build.check_in(&mut session, &buffers).expect("narrowed");
        assert_eq!(narrowed_handles(&session), ["a", "b"]);

        let full = build.check(&buffers).expect("full");
        assert!(full.1.get("b-more").is_some());
        assert_eq!(shape(&narrowed), shape(&full));

        let none = build
            .check_in(&mut session, &buffers)
            .expect("check without a change");
        assert_eq!(session.last(), &CheckPath::Unchanged);
        assert_eq!(shape(&none), shape(&full));
    }

    /// A page that breaks keeps its error, and the others' labels, until it
    /// is fixed; every step matches a full check.
    #[test]
    fn narrowed_check_agrees_with_a_full_check_across_a_break_and_a_fix() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = linked_project(root, "X");
        let build = check_build(root, &names);
        let mut session = CheckSession::default();
        build
            .check_in(&mut session, &Buffers::default())
            .expect("first check");

        let broken = buffered(root, &[("content/c.typ", "= c <c-head>\n#nope()\n")]);
        let narrowed = build.check_in(&mut session, &broken).expect("broken");
        assert_eq!(narrowed_handles(&session), ["c"]);
        assert_eq!(errors_in(&narrowed), ["content/c.typ"]);
        assert_eq!(
            shape(&narrowed),
            shape(&build.check(&broken).expect("full"))
        );

        let other = buffered(
            root,
            &[
                ("content/c.typ", "= c <c-head>\n#nope()\n"),
                ("content/d.typ", "= d <d-head>\n= d2 <d-two>\n"),
            ],
        );
        let narrowed = build.check_in(&mut session, &other).expect("other page");
        assert_eq!(narrowed_handles(&session), ["d"]);
        assert_eq!(shape(&narrowed), shape(&build.check(&other).expect("full")));

        let fixed = buffered(root, &[("content/d.typ", "= d <d-head>\n= d2 <d-two>\n")]);
        let narrowed = build.check_in(&mut session, &fixed).expect("fixed");
        assert_eq!(narrowed_handles(&session), ["c"]);
        assert!(errors_in(&narrowed).is_empty());
        assert_eq!(shape(&narrowed), shape(&build.check(&fixed).expect("full")));
        assert!(narrowed.1.get("d-two").is_some());
    }

    #[test]
    fn check_in_compiles_in_full_when_narrowing_cannot_apply() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = linked_project(root, "X");
        let build = check_build(root, &names);
        let mut session = CheckSession::default();
        build
            .check_in(&mut session, &Buffers::default())
            .expect("first check");

        // A file that is not a page.
        std::fs::write(root.join("lib.typ"), "#let x = 1\n").expect("write lib");
        let lib = buffered(root, &[("lib.typ", "#let x = 2\n")]);
        build.check_in(&mut session, &lib).expect("lib check");
        let CheckPath::Full(reason) = session.last() else {
            panic!("expected a full check, got {:?}", session.last());
        };
        assert!(reason.contains("non-vertebra"), "{reason}");

        // A page added.
        write_vertebra(root, "i", "= i\n");
        build
            .check_in(&mut session, &Buffers::default())
            .expect("check after an added page");
        assert!(matches!(session.last(), CheckPath::Full(_)));
    }

    #[test]
    fn check_in_compiles_in_full_when_narrowing_is_off() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = linked_project(root, "X");
        let mut project = ligaments_project(root, &names);
        project.config.watch = None;
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Build::prepare(project, vec![plugin], BuildOptions::default()).expect("build");
        let mut session = CheckSession::default();
        build
            .check_in(&mut session, &Buffers::default())
            .expect("first check");

        let edit = buffered(root, &[("content/c.typ", "= c2\n")]);
        build.check_in(&mut session, &edit).expect("second check");
        let CheckPath::Full(reason) = session.last() else {
            panic!("expected a full check, got {:?}", session.last());
        };
        assert!(reason.contains("not enabled"), "{reason}");
    }

    #[test]
    fn check_in_compiles_in_full_when_the_prelude_changes() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path();
        let names = linked_project(root, "X");
        std::fs::create_dir_all(root.join("content/_lib")).expect("lib dir");
        std::fs::write(root.join("content/_lib/prelude.typ"), "#let p = 1\n").expect("prelude");
        let mut project = ligaments_project(root, &names);
        project.config.spine = Some(crate::config::Spine {
            prelude: Some("_lib/prelude.typ".to_string()),
            ..Default::default()
        });
        let plugin: Box<dyn FormatPlugin> = Box::new(CapturingPlugin(Default::default()));
        let build = Build::prepare(project, vec![plugin], BuildOptions::default()).expect("build");
        let mut session = CheckSession::default();
        build
            .check_in(&mut session, &Buffers::default())
            .expect("first check");

        let edit = buffered(root, &[("content/_lib/prelude.typ", "#let p = 2\n")]);
        build.check_in(&mut session, &edit).expect("second check");
        let CheckPath::Full(reason) = session.last() else {
            panic!("expected a full check, got {:?}", session.last());
        };
        assert!(reason.contains("prelude"), "{reason}");
    }
}
