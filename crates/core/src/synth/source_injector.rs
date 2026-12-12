//! What rheo wraps around a file's own Typst before the compiler sees it.
//!
//! Two shapes, one per kind of file in a bundle: the synthesized main gets the
//! `rheo.typ` template, the bundle-root metadata helpers and the plugin's own
//! library; every other file gets the `target()` polyfill and its own
//! per-vertebra prelude/epilogue. Both are composed as [`TypstStmt`]s and
//! rendered once, so the syntax lives in [`super::typst_source`] rather than in
//! `format!` calls at the injection site.

use crate::reticulate::VertebraInjection;
use crate::synth::source_map::{AuthoredFile, SourceMap};
use crate::synth::typst_literal::TypstLiteral;
use crate::synth::typst_source::{CONTEXT_READ, SPINE_READ, TypstBlock, TypstStmt};
use crate::util::constants::{LSP_SUPPORT_DIR, METADATA_MODULE_PATH, RHEO_TEMPLATE_MODULE_PATH};
use std::borrow::Cow;
use std::collections::HashMap;
#[cfg(test)]
use std::sync::Arc;

/// A synthesized Typst source plus the map back to the authored text it
/// carries.
pub struct Synthesized {
    pub text: String,
    pub map: SourceMap,
}

/// Makes `target()` return rheo's output format, so an authored file detects
/// the format the same way under every plugin. The format is written into the
/// statement as a literal: a closure that mentioned `sys` would capture it by
/// value and hash all of `sys.inputs`. Opaque source, hence `Raw`.
fn target_polyfill(format: &str) -> String {
    format!(
        "// Polyfill target() to return rheo's output format\n#let target() = {}",
        TypstLiteral::str(format).serialize()
    )
}

/// Doc comments a language server shows on hover, keyed by the head of the
/// binding they precede. Only inline mode emits them: a real build's
/// synthesized source must not grow per page.
const BINDING_DOCS: [(&str, &str); 4] = [
    (
        "#let rheo-context() = ",
        "/// rheo's view of the project for this page.\n\
         ///\n\
         /// Fields: `handle` (this page's handle), `spine` (the page tree), \
         `spine-flat` (every page as `(handle, path, title)`), `metadata-of` \
         (call as `(rheo-context().metadata-of)(handle)`; needs `#context`), \
         `target` and `ext` (absent for PDF).\n\
         ///\n\
         /// -> dictionary\n",
    ),
    (
        "#let rheo-metadata(handle) = ",
        "/// Another page's `#set document(...)` values as a dictionary.\n\
         /// Needs `#context`; `(:)` when that page sets none.\n",
    ),
    (
        "#let rheo-index() = ",
        "/// Renders this directory's index as a list of links. A \
         `#let rheo-index() = ...` in `[spine] prelude` overrides it.\n",
    ),
    (
        "#let target() = ",
        "/// The output format rheo is compiling for, e.g. `\"html\"`. Under the \
         language server always `\"html\"`.\n",
    ),
];

/// The fields of rheo's format-global context that `sys.inputs` carries apart,
/// under `rheo-spine`.
pub const SPINE_FIELDS: [&str; 2] = ["spine", "spine-flat"];

/// rheo's own template modules: the path a build serves each at, and its text.
pub const TEMPLATE_MODULES: [(&str, &str); 2] = [
    (METADATA_MODULE_PATH, include_str!("../typ/metadata.typ")),
    (RHEO_TEMPLATE_MODULE_PATH, include_str!("../typ/rheo.typ")),
];

/// The one line in each of `typ/rheo.typ` and `typ/metadata.typ` reading the
/// context, and the one reading the spine; every other read goes through them.
const CONTEXT_FROM_INPUTS: &str = r#"#let _rheo-ctx = sys.inputs.at("rheo-context", default: (:))"#;
const SPINE_FROM_INPUTS: &str = r#"#let _rheo-spine(key) = { let s = sys.inputs.at("rheo-spine", default: none); if s == none { none } else { s.get(key) } }"#;

/// rheo's format-global context written into Typst text as literals, for a
/// compiler that cannot be handed rheo's `sys.inputs` (`--input` carries only
/// strings).
pub struct InlineContext {
    /// Replaces [`CONTEXT_FROM_INPUTS`].
    context: String,
    /// Replaces [`SPINE_FROM_INPUTS`].
    spine: String,
}

impl InlineContext {
    /// From the same `VirtualSpine::global_context` a build seeds onto
    /// `sys.inputs`, split the same way.
    pub fn new(global: &TypstLiteral) -> Self {
        let (context, spine) = global
            .partition_fields(&SPINE_FIELDS)
            .unwrap_or_else(|| (global.clone(), TypstLiteral::Dict(Vec::new())));
        Self {
            context: format!("#let _rheo-ctx = {}", context.serialize()),
            spine: format!(
                "#let _rheo-spine(key) = {}.at(key, default: none)",
                spine.serialize()
            ),
        }
    }

    /// `text` with each read of the context or spine off `sys.inputs` pointed
    /// at the literals instead.
    fn inline(&self, text: &str) -> String {
        Self::document(
            &Self::relocate(text)
                .replace(CONTEXT_FROM_INPUTS, &self.context)
                .replace(SPINE_FROM_INPUTS, &self.spine)
                .replace(CONTEXT_READ, "_rheo-ctx")
                .replace(SPINE_READ, "_rheo-spine"),
        )
    }

    /// Where a language server's compiler finds the template module a build
    /// serves at `path`.
    pub fn module_path(path: &str) -> String {
        format!("{LSP_SUPPORT_DIR}/{path}")
    }

    /// `text` with each root-absolute import of a template module pointed at
    /// [`Self::module_path`]. Rewritten here rather than threaded through
    /// [`TypstStmt`]: a vertebra's injection is rendered once, mode-agnostic,
    /// at spine time, and the templates import each other in their own text.
    fn relocate(text: &str) -> String {
        TEMPLATE_MODULES
            .iter()
            .fold(text.to_string(), |text, (path, _)| {
                text.replace(
                    &format!("\"/{path}\""),
                    &format!("\"/{}\"", Self::module_path(path)),
                )
            })
    }

    /// `text` with each line opening a known binding prefixed by its doc
    /// comment; a head mentioned mid-line or in a `//` comment is left alone.
    fn document(text: &str) -> String {
        text.split_inclusive('\n')
            .map(|line| {
                let doc = BINDING_DOCS.iter().find(|(head, _)| line.starts_with(head));
                doc.map_or(line.to_string(), |(_, doc)| format!("{doc}{line}"))
            })
            .collect()
    }

    /// The import bringing the template module's inlined `_rheo-ctx` and `_rheo-spine`
    /// into a vertebra's scope, so the spine literal lives once, not on every page.
    fn bindings() -> String {
        format!(
            "#import \"/{}\": _rheo-ctx, _rheo-spine\n",
            Self::module_path(RHEO_TEMPLATE_MODULE_PATH)
        )
    }
}

/// The Typst rheo injects around one compile's files.
pub struct SourceInjector<'a> {
    /// The rheo output format this compile targets. Only then is the
    /// `target()` polyfill injected; native PDF (`None`) keeps Typst's own
    /// `target()`.
    polyfill_target: Option<&'a str>,
    /// The plugin's own Typst library, spliced into the main file.
    plugin_library: Option<&'a str>,
    /// Per-vertebra prelude/epilogue, keyed by the file's bundle-relative path.
    injections: &'a HashMap<String, VertebraInjection>,
    /// Set, every read of rheo's context and spine is written as a literal
    /// rather than read off `sys.inputs`.
    inline_context: Option<&'a InlineContext>,
}

impl<'a> SourceInjector<'a> {
    pub fn new(
        polyfill_target: Option<&'a str>,
        plugin_library: Option<&'a str>,
        injections: &'a HashMap<String, VertebraInjection>,
    ) -> Self {
        Self {
            polyfill_target,
            plugin_library,
            injections,
            inline_context: None,
        }
    }

    pub fn with_inline_context(self, inline_context: Option<&'a InlineContext>) -> Self {
        Self {
            inline_context,
            ..self
        }
    }

    /// `text` as this injector writes rheo's own Typst: verbatim, unless the
    /// context is inlined.
    fn own(&self, text: &str) -> String {
        match self.inline_context {
            Some(inline) => inline.inline(text),
            None => text.to_string(),
        }
    }

    /// The template module served at `path`, if any: at its build path, or
    /// under [`LSP_SUPPORT_DIR`] when the context is inlined.
    pub fn template_at(&self, path: &str) -> Option<Synthesized> {
        TEMPLATE_MODULES
            .iter()
            .find(|(module, _)| match self.inline_context {
                Some(_) => InlineContext::module_path(module) == path,
                None => *module == path,
            })
            .map(|(_, text)| self.template(text))
    }

    /// One of rheo's own template modules, served whole.
    fn template(&self, text: &str) -> Synthesized {
        let text = self.own(text);
        let mut map = SourceMap::default();
        map.push_injected(text.len());
        Synthesized { text, map }
    }

    /// The bundle main: polyfill, the `rheo.typ` template, the bundle-root
    /// metadata helpers, the plugin library, the template application, then the
    /// synthesized body.
    ///
    /// `rheo-metadata-all` and `rheo-handle-title` are main-only: a single
    /// vertebra never needs every vertebra's metadata at once, nor an anchor's
    /// title lookup (anchors only appear in bundle-root `#document(...)`
    /// bodies). No format gate is needed beyond the polyfill's — marrow and
    /// beacons are only ever assembled for per-page targets anyway.
    ///
    /// `body_map` is `body`'s own map (e.g. from [`crate::reticulate::bundle_source::BundleSource::render`]),
    /// attributing marrow within it; it is shifted onto the tail of the
    /// scaffolding this method generates ahead of `body`.
    pub fn main(&self, body: &str, body_map: &SourceMap) -> Synthesized {
        let template = TypstBlock(vec![
            TypstStmt::Raw(include_str!("../typ/rheo.typ").to_string()),
            TypstStmt::MetadataHelper,
            TypstStmt::MetadataAllHelper,
            TypstStmt::HandleTitleHelper,
        ]);
        let stmts = vec![
            self.polyfill(),
            TypstStmt::Raw(self.own(&template.to_string())),
            TypstStmt::Raw(self.plugin_library.unwrap_or_default().to_string()),
            TypstStmt::Raw("#show: rheo_template".to_string()),
        ];
        let prefix = format!("{}\n\n", TypstBlock(stmts));
        let text = format!("{prefix}{body}");
        let mut map = SourceMap::default();
        map.push_injected(prefix.len());
        map.append_shifted(body_map);
        Synthesized { text, map }
    }

    /// A vertebra or partial identified by its bundle-relative path: the
    /// polyfill, that vertebra's `rheo-context()` prelude, its own source, then
    /// its metadata-beacon epilogue. A file with neither (a partial pulled in by
    /// an `#include`) is returned untouched but for the polyfill.
    pub fn vertebra(&self, rel_path: &str, body: &str) -> Synthesized {
        let injection = self.injections.get(rel_path);
        let generated: Cow<str> = match (injection, self.inline_context) {
            (Some(i), Some(inline)) => {
                (InlineContext::bindings() + &inline.inline(&i.generated)).into()
            }
            (Some(i), None) => i.generated.as_str().into(),
            (None, _) => "".into(),
        };
        let project_prelude = injection.and_then(|i| i.project_prelude.as_ref());
        let epilogue = injection.map(|i| i.epilogue.as_str()).unwrap_or_default();
        let file = || AuthoredFile {
            name: rel_path.to_string(),
            text: body.into(),
        };
        if injection.is_none() && self.polyfill_target.is_none() {
            let mut map = SourceMap::default();
            map.push_authored(file(), 0, body.len());
            return Synthesized {
                text: body.to_string(),
                map,
            };
        }
        let polyfill = TypstBlock(vec![self.polyfill()]).to_string();
        let head = match polyfill.is_empty() {
            true => polyfill,
            false => polyfill + "\n\n",
        };
        // `generated`, a literal two-newline separator, then the project's own
        // `[spine] prelude` verbatim (as spliced, i.e. with its own trailing
        // two-newline separator) when configured.
        const SEPARATOR: &str = "\n\n";
        let project_splice = project_prelude
            .map(|(_, text)| format!("{text}{SEPARATOR}"))
            .unwrap_or_default();

        let mut map = SourceMap::default();
        map.push_injected(head.len() + generated.len() + SEPARATOR.len());
        if let Some((path, text)) = project_prelude {
            map.push_authored(
                AuthoredFile {
                    name: path.clone(),
                    text: text.clone(),
                },
                0,
                text.len(),
            );
            map.push_injected(SEPARATOR.len());
        }
        map.push_authored(file(), 0, body.len());
        map.push_injected(epilogue.len());
        Synthesized {
            text: format!("{head}{generated}{SEPARATOR}{project_splice}{body}{epilogue}"),
            map,
        }
    }

    fn polyfill(&self) -> TypstStmt {
        TypstStmt::Raw(
            self.polyfill_target
                .map(target_polyfill)
                .map(|text| match self.inline_context {
                    Some(_) => InlineContext::document(&text),
                    None => text,
                })
                .unwrap_or_default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn injections(entries: &[(&str, VertebraInjection)]) -> HashMap<String, VertebraInjection> {
        entries
            .iter()
            .map(|(path, inj)| (path.to_string(), inj.clone()))
            .collect()
    }

    #[test]
    fn main_carries_template_helpers_and_plugin_library() {
        let none = injections(&[]);
        let injector = SourceInjector::new(Some("html"), Some("#let plugin-lib = 1"), &none);
        let out = injector
            .main("#document(\"a.html\")[]", &SourceMap::default())
            .text;

        assert!(out.starts_with("// Polyfill target()"));
        assert!(out.contains("#import \"/typ/metadata.typ\": rheo-metadata-all"));
        assert!(out.contains("#let plugin-lib = 1"));
        assert!(out.ends_with("#show: rheo_template\n\n#document(\"a.html\")[]"));
    }

    /// PDF compiles with Typst's own `target()`, so nothing is injected for it;
    /// an absent plugin library must not leave a blank run behind either.
    #[test]
    fn main_without_polyfill_or_plugin_library_leaves_no_gap() {
        let none = injections(&[]);
        let out = SourceInjector::new(None, None, &none)
            .main("body", &SourceMap::default())
            .text;

        assert!(!out.contains("Polyfill target()"));
        assert!(
            out.starts_with("//"),
            "template comes first: {}",
            &out[..40]
        );
        assert!(out.ends_with("rheo-handle-title\n\n#show: rheo_template\n\nbody"));
    }

    /// The polyfill is a literal: it names no `sys`, so it captures nothing,
    /// and its text depends only on the format (the parse cache keys on it).
    #[test]
    fn polyfill_is_a_literal_without_sys_inputs() {
        let none = injections(&[]);
        let out = SourceInjector::new(Some("html"), None, &none)
            .vertebra("content/a.typ", "= T")
            .text;
        assert!(out.contains("#let target() = \"html\""));
        assert!(!out.contains("sys.inputs"));
        let epub = SourceInjector::new(Some("epub"), None, &none)
            .vertebra("content/b.typ", "= T")
            .text;
        assert!(epub.contains("#let target() = \"epub\""));
    }

    #[test]
    fn vertebra_wraps_its_own_prelude_and_epilogue() {
        let map = injections(&[(
            "content/a.typ",
            VertebraInjection {
                generated: "#let rheo-context() = ()".to_string(),
                project_prelude: None,
                epilogue: "\n#beacon\n".to_string(),
            },
        )]);
        let out = SourceInjector::new(Some("html"), None, &map)
            .vertebra("content/a.typ", "= Title")
            .text;

        assert!(out.contains("#let rheo-context() = ()\n\n= Title\n#beacon\n"));
        assert!(out.starts_with("// Polyfill target()"));
    }

    #[test]
    fn vertebra_map_resolves_project_prelude_offset_to_its_own_file() {
        let map = injections(&[(
            "content/a.typ",
            VertebraInjection {
                generated: "#let rheo-context() = ()".to_string(),
                project_prelude: Some((
                    "content/_lib/prelude.typ".to_string(),
                    Arc::from("#let broken = undefined-thing"),
                )),
                epilogue: String::new(),
            },
        )]);
        let synthesized =
            SourceInjector::new(Some("html"), None, &map).vertebra("content/a.typ", "= Title");

        let prelude_offset = synthesized.text.find("undefined-thing").unwrap();
        let (file, range) = synthesized
            .map
            .resolve(&(prelude_offset..prelude_offset + "undefined-thing".len()))
            .expect("resolves");
        assert_eq!(file.name, "content/_lib/prelude.typ");
        assert_eq!(
            range,
            "#let broken = undefined-thing"
                .find("undefined-thing")
                .unwrap().."#let broken = undefined-thing".len()
        );

        let body_offset = synthesized.text.find("Title").unwrap();
        let (file, range) = synthesized
            .map
            .resolve(&(body_offset..body_offset + "Title".len()))
            .expect("resolves");
        assert_eq!(file.name, "content/a.typ");
        assert_eq!(range, "= Title".find("Title").unwrap()..7);
    }

    /// Inlining replaces whole lines, so a template edit that changes one
    /// would silently leave it reading `sys.inputs`.
    #[test]
    fn each_template_reads_sys_inputs_on_exactly_the_two_binding_lines() {
        for template in [
            include_str!("../typ/rheo.typ"),
            include_str!("../typ/metadata.typ"),
        ] {
            assert_eq!(template.matches(CONTEXT_FROM_INPUTS).count(), 1);
            assert_eq!(template.matches(SPINE_FROM_INPUTS).count(), 1);
            let reads = template
                .lines()
                .filter(|l| !l.trim_start().starts_with("//"))
                .filter(|l| {
                    l.contains("sys.inputs.at(\"rheo-context\"") || l.contains("rheo-spine\"")
                })
                .count();
            assert_eq!(reads, 2);
        }
    }

    #[test]
    fn inlined_context_leaves_no_context_or_spine_read_on_sys_inputs() {
        let map = injections(&[(
            "content/a.typ",
            VertebraInjection {
                generated: TypstStmt::ContextBinding { handle: "a".into() }.to_string(),
                project_prelude: None,
                epilogue: String::new(),
            },
        )]);
        let inline = InlineContext::new(&TypstLiteral::Dict(vec![
            ("target".to_string(), TypstLiteral::str("html")),
            ("spine-flat".to_string(), TypstLiteral::Array(vec![])),
        ]));
        let injector =
            SourceInjector::new(Some("html"), None, &map).with_inline_context(Some(&inline));
        let texts = [
            injector.main("body", &SourceMap::default()).text,
            injector.vertebra("content/a.typ", "= A").text,
            injector.template(include_str!("../typ/metadata.typ")).text,
        ];
        for text in texts {
            assert!(!text.contains("sys.inputs.rheo-context"));
            assert!(!text.contains("sys.inputs.rheo-spine"));
            assert!(!text.contains("sys.inputs.at(\"rheo-context\""));
            assert!(!text.contains("sys.inputs.at(\"rheo-spine\""));
        }
        let vertebra = injector.vertebra("content/a.typ", "= A").text;
        assert!(vertebra.contains("#import \"/.rheo/lsp/typ/rheo.typ\": _rheo-ctx, _rheo-spine"));
        assert!(!vertebra.contains("#let _rheo-spine"));
        assert!(!vertebra.contains("#let _rheo-ctx"));
    }

    #[test]
    fn inline_mode_documents_bindings_and_a_real_build_does_not() {
        let map = injections(&[(
            "content/a.typ",
            VertebraInjection {
                generated: TypstStmt::ContextBinding { handle: "a".into() }.to_string(),
                project_prelude: None,
                epilogue: String::new(),
            },
        )]);
        let inline = InlineContext::new(&TypstLiteral::Dict(vec![]));
        let documented = SourceInjector::new(Some("html"), None, &map)
            .with_inline_context(Some(&inline))
            .vertebra("content/a.typ", "= A")
            .text;
        assert!(documented.contains("/// -> dictionary\n#let rheo-context() = "));
        assert!(documented.contains("language server always `\"html\"`.\n#let target() = "));
        let real = SourceInjector::new(Some("html"), None, &map)
            .vertebra("content/a.typ", "= A")
            .text;
        assert!(!real.contains("///"));
    }

    /// A partial with no injection under a format that needs no polyfill is
    /// handed to Typst exactly as authored.
    #[test]
    fn untouched_file_is_returned_verbatim() {
        let none = injections(&[]);
        let out = SourceInjector::new(None, None, &none)
            .vertebra("content/partial.typ", "= P")
            .text;
        assert_eq!(out, "= P");
    }

    /// A vertebra with a polyfill and a prelude resolves a byte offset of the
    /// body back to the body's own offset.
    #[test]
    fn vertebra_map_resolves_body_offset_to_the_body_file() {
        let map = injections(&[(
            "content/a.typ",
            VertebraInjection {
                generated: "#let rheo-context() = ()".to_string(),
                project_prelude: None,
                epilogue: "\n#beacon\n".to_string(),
            },
        )]);
        let synthesized =
            SourceInjector::new(Some("html"), None, &map).vertebra("content/a.typ", "= Title");

        let offset = synthesized.text.find("Title").unwrap();
        let (file, range) = synthesized
            .map
            .resolve(&(offset..offset + "Title".len()))
            .expect("resolves");
        assert_eq!(file.name, "content/a.typ");
        assert_eq!(range, "= Title".find("Title").unwrap()..7);
    }
}
