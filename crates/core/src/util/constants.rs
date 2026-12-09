/// File extension constants and shared regex patterns used throughout rheo
// File extensions
pub const TYP_EXT: &str = ".typ";

/// Filename, directly under `content_dir`, whose Typst is emitted as marrow — at
/// the bundle root, outside every document — rather than compiled as a vertebra.
///
/// Position-agnostic: a project's copy lands wherever `[marrow] position`
/// says, a package's always in the epilogue. Either way the two explicit names
/// below outrank it.
pub const MARROW_FILE: &str = ".marrow.typ";

/// Marrow spliced before every document. Outranks [`MARROW_FILE`].
pub const MARROW_PROLOGUE_FILE: &str = ".marrow.prologue.typ";

/// Marrow spliced after every document. Outranks [`MARROW_FILE`].
pub const MARROW_EPILOGUE_FILE: &str = ".marrow.epilogue.typ";

/// Every reserved marrow filename, for the scan that must keep all of them out
/// of the vertebra list.
pub const MARROW_RESERVED_FILES: [&str; 2] = [MARROW_PROLOGUE_FILE, MARROW_EPILOGUE_FILE];

/// Prefix reserved for bundle assets consumed internally by rheo itself.
///
/// An `asset()` whose path starts with this prefix (e.g. `.rheo/head.html`) is
/// never written to a plugin's output directory, never embedded in a
/// container format (EPUB), and never served by the dev server — it is
/// stripped out and consumed by core before plugins see it. See
/// [`crate::transclude::ControlAssets`].
pub const CONTROL_ASSET_PREFIX: &str = ".rheo/";

/// Prefix reserved for the per-vertebra metadata beacon label rendered by
/// [`crate::synth::typst_source::TypstStmt::MetadataBeacon`] (`<rheo-meta:<handle>>`).
/// An author-authored label starting with this prefix is a hard build error —
/// see [`crate::reticulate::spine::VirtualSpine::build`].
pub const RESERVED_META_LABEL_PREFIX: &str = "rheo-meta:";

/// Prefix reserved for the ligaments protocol — a package's
/// `rheo-ligament-attach`/`rheo-ligament-bind` calls (`crates/core/src/typ/rheo.typ`)
/// emit `#metadata(..)<rheo-ligament:attach>`/`<rheo-ligament:bind>` elements
/// under this prefix, harvested per compile by [`crate::build::Build`]. See
/// `docs/contract.md`'s "Ligaments" section for the full shape. An
/// author-authored label starting with this prefix is a hard build error, the
/// same as [`RESERVED_META_LABEL_PREFIX`].
pub const RESERVED_LIGAMENT_LABEL_PREFIX: &str = "rheo-ligament:";

/// Project-root-relative path `RheoWorld` serves `typ/metadata.typ` under, for
/// the `#import "/<METADATA_MODULE_PATH>": ...` statements
/// [`crate::synth::typst_source::TypstStmt`]'s metadata-helper variants render.
pub const METADATA_MODULE_PATH: &str = "typ/metadata.typ";

/// Project-root-relative path `RheoWorld` serves `typ/rheo.typ` under, for the
/// `#import "/<RHEO_TEMPLATE_MODULE_PATH>": rheo-index-at` statement
/// [`crate::synth::typst_source::TypstStmt::IndexHelper`] renders. The same
/// file is also spliced wholesale into the bundle main
/// (`crate::synth::source_injector::SourceInjector::main`); serving it here
/// too, as an independently importable module, is what lets a vertebra's own
/// default `rheo-index()` reuse `rheo.typ`'s private `_rheo-href` instead of
/// duplicating it, the same way `METADATA_MODULE_PATH` does for the metadata
/// helpers.
pub const RHEO_TEMPLATE_MODULE_PATH: &str = "typ/rheo.typ";

/// Project-relative virtual path a bundle world serves its synthesized main at.
pub const BUNDLE_MAIN_PATH: &str = "rheo_spine.typ";

/// rheo's own directory inside a project, never scanned for Typst.
pub const RHEO_DIR: &str = ".rheo";

/// Project-relative directory a language server writes rheo's support files
/// to, so its own compiler finds the modules inline-mode text imports.
pub const LSP_SUPPORT_DIR: &str = ".rheo/lsp";

/// Project-root file a language server writes its bundle main to, so relative
/// paths in it resolve against the project as they do in a real build.
pub const LSP_BUNDLE_MAIN_PATH: &str = ".rheo-lsp.typ";
pub const PDF_EXT: &str = ".pdf";
pub const HTML_EXT: &str = ".html";
pub const XHTML_EXT: &str = ".xhtml";
pub const EPUB_EXT: &str = ".epub";
