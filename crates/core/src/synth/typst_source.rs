//! A minimal Typst *statement* model for the source rheo synthesizes.
//!
//! Where [`TypstLiteral`](super::typst_literal::TypstLiteral) models a Typst
//! *value*, [`TypstStmt`] models a top-level *statement* rheo injects into the
//! compiled bundle — a `#let` prelude, a per-page `state().update()`, a
//! `#document(..)[..]` wrapper, a cross-vertebra handle anchor, an `#include`.
//! Assembling the synthesized source from these typed statements keeps the
//! Typst syntax and escaping in one place instead of hand-written, separately
//! escaped strings at each injection site.
//!
//! Opaque source rheo does not construct field-by-field — the `rheo.typ`
//! template, the `target()` polyfill, a vertebra's own authored text — is not
//! modeled here; it rides as [`TypstStmt::Raw`] when it needs to sit in a
//! statement list.

use crate::reticulate::handle::Handle;
use crate::synth::typst_literal::{TypstLiteral, escape_typst_content};
use crate::util::constants::{
    METADATA_MODULE_PATH, RESERVED_LIGAMENT_LABEL_PREFIX, RHEO_TEMPLATE_MODULE_PATH,
};
use std::fmt;

/// How [`TypstStmt::ContextBinding`] reads the format-global context.
pub(crate) const CONTEXT_READ: &str = "sys.inputs.rheo-context";
/// How [`TypstStmt::ContextBinding`] reads one spine field, called with its key.
pub(crate) const SPINE_READ: &str = "sys.inputs.rheo-spine.get";

/// A synthesized top-level Typst statement, rendered via [`fmt::Display`].
///
/// `Display` emits the bare statement — no surrounding indentation or trailing
/// newline — so callers control layout. [`TypstStmt::Document`] is the one
/// exception: it renders its own multi-line block (header, indented body,
/// closing `]`).
pub enum TypstStmt {
    /// Verbatim Typst source (template blobs, polyfills, `#show: …` application).
    Raw(String),
    /// `#let <name> = <value>`.
    // No current call site constructs this — every present-day `#let` this
    // module emits (context/index bindings, metadata helpers) has its own
    // dedicated variant instead. Kept as the general form a future Mould
    // producer or plugin can reach for rather than hand-writing `format!`.
    #[allow(dead_code)]
    Let { name: String, value: TypstLiteral },
    /// The per-vertebra `rheo-context` binding, as a zero-arg function that
    /// composes this file's `handle` with the format-global values spread from
    /// `sys.inputs.rheo-context`, the spine read from `sys.inputs.rheo-spine`,
    /// and a `metadata-of` closure (see [`TypstStmt::MetadataHelper`]) any
    /// vertebra can call to read another vertebra's beacon:
    /// `#let rheo-context() = (handle: "<handle>", metadata-of: rheo-metadata, ..sys.inputs.rheo-context, spine: sys.inputs.rheo-spine.get("spine"), spine-flat: sys.inputs.rheo-spine.get("spine-flat"))`.
    /// The function form lets authors mock it under vanilla Typst; reading
    /// `sys.inputs` keeps the (potentially large) spine stored once rather
    /// than baked into every vertebra. `sys.inputs` reads need no `#context`, so
    /// authors still read `rheo-context().handle` directly. Since `metadata-of`
    /// is a dict field rather than a method, calling it needs the awkward but
    /// necessary `(rheo-context().metadata-of)("some-handle")` form, not
    /// `rheo-context().metadata-of("some-handle")`.
    ContextBinding { handle: Handle },
    /// Brings `rheo-metadata` into scope once per vertebra ahead of
    /// [`TypstStmt::ContextBinding`] (which references it as `metadata-of`):
    /// an `#import` of the real query function from the synthetic
    /// `typ/metadata.typ` module `RheoWorld` serves (see
    /// [`crate::util::constants::METADATA_MODULE_PATH`]), wrapped in a
    /// same-named local `#let` so the imported binding's own name
    /// (`rheo-metadata-impl`) never leaks to authors. Reads another
    /// vertebra's [`TypstStmt::MetadataBeacon`] via `query()`, returning its
    /// published fields as a dict (or `(:)` if no beacon with that handle was
    /// found — e.g. under a `SingleCombined` layout, where no beacon is
    /// emitted at all).
    MetadataHelper,
    /// Brings `rheo-metadata-all` into scope: the bundle-root ("marrow
    /// scope") only companion to [`TypstStmt::MetadataHelper`], for the
    /// common marrow case of "every vertebra's metadata at once" (an Atom
    /// feed, a sitemap, a search index). Maps
    /// `sys.inputs.rheo-spine.get("spine-flat")` (each entry carrying only
    /// `handle`/`path`/`title`) through `rheo-metadata`, overlaying its
    /// resolved fields (`title`/`author`/`description`/`keywords`/`date`,
    /// when present) onto each `(handle, path)` pair. Deliberately injected
    /// only at the bundle root (see `world.rs`'s `source()`), never into the
    /// per-vertebra prelude — a vertebra itself has no need to enumerate
    /// every vertebra's metadata, only marrow-authored code does.
    MetadataAllHelper,
    /// Brings `rheo-index-at` into scope once per vertebra, immediately after
    /// [`TypstStmt::ContextBinding`]: an `#import` of the default (and
    /// overridable) directory-index renderer from the synthetic
    /// `typ/rheo.typ` module `RheoWorld` serves at
    /// [`crate::util::constants::RHEO_TEMPLATE_MODULE_PATH`] — the same file
    /// spliced wholesale into the bundle main, served here instead as an
    /// importable module so a vertebra's own `rheo-index()` can reuse
    /// `rheo.typ`'s private `_rheo-href` without duplicating it. Takes the
    /// handle as an argument rather than reading `state`, so it works under a
    /// `SingleCombined` (PDF) layout too. Paired with
    /// [`TypstStmt::IndexBinding`], which binds it to this vertebra's own
    /// handle.
    IndexHelper,
    /// `#let rheo-index() = rheo-index-at(rheo-context().handle)` — binds the
    /// zero-arg `rheo-index()` every vertebra calls to
    /// [`TypstStmt::IndexHelper`]'s `rheo-index-at`, closed over this
    /// vertebra's own handle. Emitted immediately after `IndexHelper`, so a
    /// project's own `#let rheo-index() = ...` (from `[spine] prelude`,
    /// spliced after it) shadows this default. A synthesized directory-index
    /// vertebra's whole body is a call to `rheo-index()`.
    IndexBinding,
    /// Brings `rheo-handle-title` into scope at the bundle root, alongside
    /// [`TypstStmt::MetadataAllHelper`], for every [`TypstStmt::HandleAnchor`]
    /// in the same compile to call. Looks up the owning vertebra's live
    /// `document.title` via its metadata beacon, falling back to the
    /// path-derived title when no beacon was found.
    HandleTitleHelper,
    /// A per-vertebra metadata "beacon": a labelled, hidden `#metadata(...)`
    /// element publishing this vertebra's own resolved `#set document(...)`
    /// values (`title`/`author`/`description`/`keywords`/`date`), queryable by
    /// any other vertebra in the same bundle compile via
    /// [`TypstStmt::MetadataHelper`]'s `rheo-metadata`. Emitted as a vertebra
    /// *epilogue* (after the vertebra's own body), never injected after the
    /// synthesized bundle main's `#include` — a `set document(...)` rule
    /// inside an `#include`d module does not leak to bundle-root siblings, but
    /// `document.title`/etc. do see it via Typst's realization/introspection.
    /// Only emitted for `OnePerVertebra` layouts (HTML/EPUB); combined PDF
    /// leaks cross-vertebra `set document(...)` state within its one shared
    /// `#document(...)`, so no beacon is emitted there.
    MetadataBeacon { handle: Handle },
    /// `#state("<key>").update(<value>)`.
    // No current call site constructs this — see `Let`'s note above; the
    // per-page handle state `typ/rheo.typ`'s `rheo-page-init` updates is
    // reached via `PageInit` instead.
    #[allow(dead_code)]
    StateUpdate { key: String, value: TypstLiteral },
    /// `#rheo-page-init("<handle>")` — the per-document init hook defined in
    /// `typ/rheo.typ`: it publishes the page handle to `state` and, for per-page
    /// (html/epub) output, resets the footnote counter so each page numbers its
    /// footnotes from 1.
    PageInit { handle: Handle },
    /// `#show link: rheo-link-rule("<handle>")` — the cross-vertebra link rule
    /// from `typ/rheo.typ`, applied per `#document` and closed over that page's
    /// handle so its depth arithmetic needs no `state` read and therefore no
    /// `#context`.
    ///
    /// Emitted immediately after [`TypstStmt::PageInit`], because a `#show` at
    /// the top of a markup block scopes to the rest of that block: every anchor
    /// and every `#include` after it is covered, and nothing outside this
    /// `#document` is. It replaces a bundle-global `#show link: it => context {…}`
    /// that decided handle membership with `query(it.dest)` — order-dependent, and
    /// so a coin flip whenever a project attached a vertebra's handle to an element
    /// of its own. See `typ/rheo.typ`'s `rheo-link-rule` for the measurement,
    /// including what this change does NOT fix.
    LinkRule { handle: Handle },
    /// A cross-vertebra handle anchor: a labeled, hidden `rheo-handle` `#figure`
    /// so `@label` / `#link(<label>)` resolve across the bundle. The figure's
    /// body calls `rheo-handle-title` (brought into scope by
    /// [`TypstStmt::HandleTitleHelper`]), a live `#context` query of the
    /// owning vertebra's [`TypstStmt::MetadataBeacon`] (`rheo-meta:<handle>`),
    /// so `@handle` display text tracks that vertebra's *current*
    /// `document.title` rather than a title baked in at bundle-synthesis
    /// time. `handle` is the vertebra's canonical handle (the beacon query
    /// target, shared by every anchor belonging to that vertebra);
    /// `fallback_title` is the path-derived title passed through when no
    /// beacon is found (combined PDF layouts, which emit no beacons).
    HandleAnchor {
        label: String,
        handle: Handle,
        fallback_title: String,
    },
    /// `#include "<path>"`.
    Include { path: String },
    /// A `#document("<output_path>", format: "<format>", title: [<title>])[ … ]`
    /// block wrapping a body of statements, each rendered indented.
    Document {
        output_path: String,
        format: String,
        title: String,
        body: Vec<TypstStmt>,
    },
}

/// A run of statements rendered as one block: each statement separated by a
/// blank line, with empty [`TypstStmt::Raw`] entries dropped so an absent
/// optional injection (no plugin library, no polyfill) leaves no gap behind.
pub struct TypstBlock(pub Vec<TypstStmt>);

impl fmt::Display for TypstBlock {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for stmt in self.0.iter().filter(|s| !s.is_empty()) {
            if !first {
                f.write_str("\n\n")?;
            }
            write!(f, "{stmt}")?;
            first = false;
        }
        Ok(())
    }
}

/// Quote `s` as a Typst string literal (escaped), for splicing a handle or
/// key into a statement's rendered source.
fn quote(s: impl AsRef<str>) -> String {
    TypstLiteral::str(s.as_ref()).serialize()
}

impl TypstStmt {
    /// Whether this statement renders to nothing — only an empty `Raw` can.
    fn is_empty(&self) -> bool {
        matches!(self, TypstStmt::Raw(s) if s.is_empty())
    }
}

impl fmt::Display for TypstStmt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TypstStmt::Raw(s) => f.write_str(s),
            TypstStmt::Let { name, value } => {
                write!(f, "#let {} = {}", name, value.serialize())
            }
            TypstStmt::ContextBinding { handle } => write!(
                f,
                "#let rheo-context() = (handle: {}, metadata-of: rheo-metadata, ..{CONTEXT_READ}, \
                 spine: {SPINE_READ}(\"spine\"), spine-flat: {SPINE_READ}(\"spine-flat\"))",
                quote(handle)
            ),
            TypstStmt::MetadataHelper => write!(
                f,
                "#import \"/{METADATA_MODULE_PATH}\": rheo-metadata-impl\n\
                 #let rheo-metadata(handle) = rheo-metadata-impl(handle)"
            ),
            TypstStmt::MetadataAllHelper => {
                write!(f, "#import \"/{METADATA_MODULE_PATH}\": rheo-metadata-all")
            }
            TypstStmt::IndexHelper => {
                write!(f, "#import \"/{RHEO_TEMPLATE_MODULE_PATH}\": rheo-index-at")
            }
            TypstStmt::IndexBinding => {
                write!(
                    f,
                    "#let rheo-index() = rheo-index-at(rheo-context().handle)"
                )
            }
            TypstStmt::HandleTitleHelper => {
                write!(f, "#import \"/{METADATA_MODULE_PATH}\": rheo-handle-title")
            }
            TypstStmt::MetadataBeacon { handle } => write!(
                f,
                "#context [#metadata((handle: {handle_lit}, title: document.title, author: document.author, description: document.description, keywords: document.keywords, date: document.date)) <{label}>\n#metadata((page: {handle_lit}, key: {ligament_key_lit}, value: (handle: {handle_lit}, title: document.title, author: document.author, description: document.description, keywords: document.keywords, date: document.date))) <{ligament_label}attach>]",
                handle_lit = quote(handle),
                label = handle.meta_label(),
                ligament_key_lit = quote(handle.meta_label()),
                ligament_label = RESERVED_LIGAMENT_LABEL_PREFIX,
            ),
            TypstStmt::StateUpdate { key, value } => {
                write!(f, "#state({}).update({})", quote(key), value.serialize())
            }
            TypstStmt::PageInit { handle } => write!(f, "#rheo-page-init({})", quote(handle)),
            TypstStmt::LinkRule { handle } => {
                write!(f, "#show link: rheo-link-rule({})", quote(handle))
            }
            TypstStmt::HandleAnchor {
                label,
                handle,
                fallback_title,
            } => write!(
                f,
                "#figure([#rheo-handle-title({handle_lit}, [{fallback}])], kind: \"rheo-handle\", supplement: none) <{label}>",
                handle_lit = quote(handle),
                fallback = escape_typst_content(fallback_title),
            ),
            TypstStmt::Include { path } => write!(f, "#include \"{}\"", path),
            TypstStmt::Document {
                output_path,
                format,
                title,
                body,
            } => {
                writeln!(
                    f,
                    "#document(\"{}\", format: \"{}\", title: [{}])[",
                    output_path,
                    format,
                    escape_typst_content(title)
                )?;
                for stmt in body {
                    writeln!(f, "  {stmt}")?;
                }
                write!(f, "]")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn let_renders_binding_with_serialized_value() {
        let stmt = TypstStmt::Let {
            name: "rheo-context".into(),
            value: TypstLiteral::Dict(vec![("handle".into(), TypstLiteral::str("intro"))]),
        };
        assert_eq!(stmt.to_string(), "#let rheo-context = (handle: \"intro\")");
    }

    #[test]
    fn context_binding_composes_handle_with_sys_inputs() {
        let stmt = TypstStmt::ContextBinding {
            handle: "chapters:ch1".into(),
        };
        assert_eq!(
            stmt.to_string(),
            "#let rheo-context() = (handle: \"chapters:ch1\", metadata-of: rheo-metadata, ..sys.inputs.rheo-context, \
             spine: sys.inputs.rheo-spine.get(\"spine\"), spine-flat: sys.inputs.rheo-spine.get(\"spine-flat\"))"
        );
    }

    #[test]
    fn metadata_helper_imports_and_rewraps_rheo_metadata() {
        let stmt = TypstStmt::MetadataHelper;
        assert_eq!(
            stmt.to_string(),
            "#import \"/typ/metadata.typ\": rheo-metadata-impl\n\
             #let rheo-metadata(handle) = rheo-metadata-impl(handle)"
        );
    }

    #[test]
    fn index_helper_imports_rheo_index_at_from_rheo_typ() {
        let stmt = TypstStmt::IndexHelper;
        assert_eq!(stmt.to_string(), "#import \"/typ/rheo.typ\": rheo-index-at");
    }

    #[test]
    fn index_binding_calls_rheo_index_at_with_own_handle() {
        let stmt = TypstStmt::IndexBinding;
        assert_eq!(
            stmt.to_string(),
            "#let rheo-index() = rheo-index-at(rheo-context().handle)"
        );
    }

    #[test]
    fn metadata_all_helper_imports_rheo_metadata_all() {
        let stmt = TypstStmt::MetadataAllHelper;
        assert_eq!(
            stmt.to_string(),
            "#import \"/typ/metadata.typ\": rheo-metadata-all"
        );
    }

    #[test]
    fn handle_title_helper_imports_rheo_handle_title() {
        let stmt = TypstStmt::HandleTitleHelper;
        assert_eq!(
            stmt.to_string(),
            "#import \"/typ/metadata.typ\": rheo-handle-title"
        );
    }

    #[test]
    fn metadata_beacon_quotes_handle_in_value_and_label() {
        let stmt = TypstStmt::MetadataBeacon {
            handle: "chapters:intro".into(),
        };
        assert_eq!(
            stmt.to_string(),
            "#context [#metadata((handle: \"chapters:intro\", title: document.title, author: document.author, description: document.description, keywords: document.keywords, date: document.date)) <rheo-meta:chapters:intro>\n\
             #metadata((page: \"chapters:intro\", key: \"rheo-meta:chapters:intro\", value: (handle: \"chapters:intro\", title: document.title, author: document.author, description: document.description, keywords: document.keywords, date: document.date))) <rheo-ligament:attach>]"
        );
    }

    #[test]
    fn state_update_quotes_key_and_value() {
        let stmt = TypstStmt::StateUpdate {
            key: "rheo-handle".into(),
            value: TypstLiteral::str("chapters:ch1"),
        };
        assert_eq!(
            stmt.to_string(),
            "#state(\"rheo-handle\").update(\"chapters:ch1\")"
        );
    }

    #[test]
    fn page_init_quotes_handle() {
        let stmt = TypstStmt::PageInit {
            handle: "chapters:ch1".into(),
        };
        assert_eq!(stmt.to_string(), "#rheo-page-init(\"chapters:ch1\")");
    }

    #[test]
    fn handle_anchor_calls_rheo_handle_title_with_quoted_handle_and_fallback() {
        let stmt = TypstStmt::HandleAnchor {
            label: "intro".into(),
            handle: "intro".into(),
            fallback_title: "Intro".into(),
        };
        assert_eq!(
            stmt.to_string(),
            "#figure([#rheo-handle-title(\"intro\", [Intro])], kind: \"rheo-handle\", supplement: none) <intro>"
        );
    }

    #[test]
    fn handle_anchor_uses_vertebra_handle_for_query_even_for_escape_alias_label() {
        // An escape-alias anchor (`<handle.typ>`) has a different `label` than
        // the vertebra's canonical `handle`, but must query the SAME beacon.
        let stmt = TypstStmt::HandleAnchor {
            label: "intro.typ".into(),
            handle: "intro".into(),
            fallback_title: "Intro".into(),
        };
        assert_eq!(
            stmt.to_string(),
            "#figure([#rheo-handle-title(\"intro\", [Intro])], kind: \"rheo-handle\", supplement: none) <intro.typ>"
        );
    }

    #[test]
    fn document_wraps_indented_body() {
        let doc = TypstStmt::Document {
            output_path: "chapters/ch1.html".into(),
            format: "html".into(),
            title: "Chapter 1".into(),
            body: vec![
                TypstStmt::StateUpdate {
                    key: "rheo-handle".into(),
                    value: TypstLiteral::str("chapters:ch1"),
                },
                TypstStmt::Include {
                    path: "content/chapters/ch1.typ".into(),
                },
            ],
        };
        assert_eq!(
            doc.to_string(),
            "#document(\"chapters/ch1.html\", format: \"html\", title: [Chapter 1])[\n  \
             #state(\"rheo-handle\").update(\"chapters:ch1\")\n  \
             #include \"content/chapters/ch1.typ\"\n]"
        );
    }
}
