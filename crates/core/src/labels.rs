//! Every label a compiled project carries, each tied to the place an author
//! wrote it — however it was made: literally, by project code, inside a
//! package from a string the author passed in, or as one of rheo's own
//! per-page handle anchors.

use crate::buffers::Buffers;
use crate::parser::LabelSites;
use crate::reticulate::handle::Handle;
use crate::reticulate::spine::Vertebra;
use crate::util::constants::{RESERVED_LIGAMENT_LABEL_PREFIX, RESERVED_META_LABEL_PREFIX};
use crate::world::RheoWorld;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::{Path, PathBuf};
use typst::introspection::Introspector as _;
use typst::syntax::{LinkedNode, Source, SyntaxKind, VirtualRoot, ast};

/// A byte range in an authored, project-relative file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LabelSite {
    pub file: PathBuf,
    pub range: Range<usize>,
}

/// One label in the compiled project.
#[derive(Debug, Clone)]
pub struct CompiledLabel {
    pub name: String,
    /// The page the labelled element lands on, when it lands on one.
    pub page: Option<Handle>,
    /// Where an author would want "go to definition" to land.
    pub site: Option<LabelSite>,
}

/// Every non-internal label of one compile, by name; the first of duplicates wins.
#[derive(Debug, Default, Clone)]
pub struct LabelIndex {
    labels: Vec<CompiledLabel>,
    by_name: HashMap<String, usize>,
}

impl LabelIndex {
    /// Index every labelled element of `bundle`, compiled in `world` from
    /// `vertebrae`; `content_dir` is project-relative.
    pub(crate) fn from_bundle(
        bundle: &typst_bundle::Bundle,
        world: &RheoWorld,
        vertebrae: &[Vertebra],
        content_dir: &Path,
    ) -> Self {
        let sites = Sites {
            world,
            content_dir,
            by_output: vertebrae
                .iter()
                .map(|v| (v.output_path.as_str(), v))
                .collect(),
            by_handle: vertebrae
                .iter()
                .flat_map(|v| {
                    std::iter::once(v.handle.as_str())
                        .chain(v.extra_handles.iter().map(String::as_str))
                        .map(move |h| (h, v))
                })
                .collect(),
        };
        let mut index = Self::default();
        for content in bundle.introspector.query_labelled().iter() {
            let Some(label) = content.label() else {
                continue;
            };
            let name = label.resolve().as_str().to_string();
            if Self::is_internal(&name) || index.by_name.contains_key(&name) {
                continue;
            }
            let page = content
                .location()
                .and_then(|loc| bundle.introspector.path(loc))
                .and_then(|path| sites.by_output.get(path.get_without_slash()).copied());
            let site = sites.site(&name, content.span(), page);
            index.by_name.insert(name.clone(), index.labels.len());
            index.labels.push(CompiledLabel {
                name,
                page: page.map(|v| v.handle.clone()),
                site,
            });
        }
        index
    }

    /// This index with `fresh`'s labels in place of those of the `recompiled`
    /// pages, whose sources are `files` (project-relative), and of any name
    /// `fresh` defines. A label tied to no page is the recompiled pages' own
    /// when its site is in one of `files`.
    pub(crate) fn replaced_by(
        &self,
        fresh: Self,
        recompiled: &HashSet<Handle>,
        files: &HashSet<String>,
    ) -> Self {
        let own = |label: &CompiledLabel| match &label.page {
            Some(page) => recompiled.contains(page),
            None => label
                .site
                .as_ref()
                .is_some_and(|site| files.contains(site.file.to_string_lossy().as_ref())),
        };
        let mut merged = Self::default();
        for label in self
            .labels
            .iter()
            .filter(|l| !own(l) && fresh.get(&l.name).is_none())
            .chain(&fresh.labels)
        {
            if !merged.by_name.contains_key(&label.name) {
                merged
                    .by_name
                    .insert(label.name.clone(), merged.labels.len());
                merged.labels.push(label.clone());
            }
        }
        merged
    }

    /// Index each of `pages` (paths relative to `root`) with its canonical
    /// handle label, when given, and the label definitions found by parsing
    /// it, buffered text first; no compile runs, so a label only a compile
    /// mints is absent. An unreadable page keeps its handle label only.
    pub fn scanned<'a>(
        root: &Path,
        pages: impl IntoIterator<Item = (&'a str, Option<&'a Handle>)>,
        buffers: &Buffers,
    ) -> Self {
        let mut index = Self::default();
        for (page, handle) in pages {
            if let Some(handle) = handle
                && !index.by_name.contains_key(handle.as_str())
            {
                index
                    .by_name
                    .insert(handle.as_str().into(), index.labels.len());
                index.labels.push(CompiledLabel {
                    name: handle.as_str().into(),
                    page: Some(handle.clone()),
                    site: Some(LabelSite {
                        file: page.into(),
                        range: 0..0,
                    }),
                });
            }
            let Ok(text) = buffers.read_to_string(&root.join(page)) else {
                continue;
            };
            for def in LabelSites::from_source(&Source::detached(text)).definitions {
                if Self::is_internal(&def.name) || index.by_name.contains_key(&def.name) {
                    continue;
                }
                index.by_name.insert(def.name.clone(), index.labels.len());
                index.labels.push(CompiledLabel {
                    name: def.name,
                    page: None,
                    site: Some(LabelSite {
                        file: page.into(),
                        range: def.range,
                    }),
                });
            }
        }
        index
    }

    /// An index of `labels`, in order; the first of duplicate names wins.
    pub fn from_labels(labels: Vec<CompiledLabel>) -> Self {
        let mut index = Self::default();
        for label in labels {
            if !index.by_name.contains_key(&label.name) {
                index.by_name.insert(label.name.clone(), index.labels.len());
                index.labels.push(label);
            }
        }
        index
    }

    pub fn get(&self, name: &str) -> Option<&CompiledLabel> {
        self.by_name.get(name).map(|&i| &self.labels[i])
    }

    /// The label an author's `name` stands for: the exact `name` when indexed,
    /// else the first label in index order whose name ends in `name` at a
    /// segment boundary, as when a template mints `idea:x` from a literal
    /// `<x>`. For definition and hover only; `get` stays exact.
    pub fn resolve(&self, name: &str) -> Option<&CompiledLabel> {
        self.get(name).or_else(|| {
            if name.is_empty() {
                return None;
            }
            self.labels
                .iter()
                .find(|l| l.name != name && AuthorString::is_suffix(&l.name, name))
        })
    }

    pub fn iter(&self) -> impl Iterator<Item = &CompiledLabel> {
        self.labels.iter()
    }

    fn is_internal(name: &str) -> bool {
        [
            RESERVED_META_LABEL_PREFIX,
            RESERVED_LIGAMENT_LABEL_PREFIX,
            crate::build::MINT_LABEL_PREFIX,
        ]
        .iter()
        .any(|prefix| name.starts_with(prefix))
    }
}

/// What resolving a label's site needs from the compile.
struct Sites<'a> {
    world: &'a RheoWorld,
    content_dir: &'a Path,
    by_output: HashMap<&'a str, &'a Vertebra>,
    by_handle: HashMap<&'a str, &'a Vertebra>,
}

impl Sites<'_> {
    /// The first of: the element's own span, when authored in a project file
    /// under the content directory; the start of the page a handle anchor
    /// names; on the element's page, the string or label literal the label's name
    /// ends with, else that page's start.
    fn site(
        &self,
        name: &str,
        span: typst::syntax::Span,
        page: Option<&Vertebra>,
    ) -> Option<LabelSite> {
        self.authored(span)
            .or_else(|| self.by_handle.get(name).and_then(|v| Self::page_start(v)))
            .or_else(|| {
                let page = page?;
                let range = AuthorString::find(name, &page.source)?;
                Self::page_start(page).map(|site| LabelSite { range, ..site })
            })
            .or_else(|| page.and_then(Self::page_start))
    }

    fn authored(&self, span: typst::syntax::Span) -> Option<LabelSite> {
        let located = self.world.locate(span.into())?;
        if !matches!(located.id.root(), VirtualRoot::Project) {
            return None;
        }
        let (file, range) = located.authored?;
        let file = PathBuf::from(file.name);
        file.starts_with(self.content_dir)
            .then_some(LabelSite { file, range })
    }

    fn page_start(vertebra: &Vertebra) -> Option<LabelSite> {
        (!vertebra.synthesized).then(|| LabelSite {
            file: vertebra.rel_path.clone().into(),
            range: 0..0,
        })
    }
}

/// A string or label literal whose value a label's name ends with, at a
/// segment boundary — how a label minted from an author's string or label
/// finds that literal.
/// Whether label `name` ends in `value` at a segment boundary (`:`, `.`, `-`
/// or `/`), with a non-empty `value`: `idea:x` ends in `x`, `idea:xx` does not.
pub fn is_segment_suffix(name: &str, value: &str) -> bool {
    AuthorString::is_suffix(name, value)
}

struct AuthorString;

impl AuthorString {
    /// The range of the longest such literal in `source` (first on a tie).
    fn find(name: &str, source: &str) -> Option<Range<usize>> {
        let root = typst::syntax::parse(source);
        let mut best: Option<(usize, Range<usize>)> = None;
        let mut stack = vec![LinkedNode::new(&root)];
        while let Some(node) = stack.pop() {
            let value = match node.kind() {
                SyntaxKind::Str => node.cast::<ast::Str>().map(|s| s.get().to_string()),
                SyntaxKind::Label => node.cast::<ast::Label>().map(|l| l.get().to_string()),
                _ => None,
            };
            if let Some(value) = value
                && Self::is_suffix(name, &value)
                && best.as_ref().is_none_or(|(len, range)| {
                    value.len() > *len || (value.len() == *len && node.offset() < range.start)
                })
            {
                best = Some((value.len(), node.range()));
            }
            stack.extend(node.children());
        }
        best.map(|(_, range)| range)
    }

    fn is_suffix(name: &str, value: &str) -> bool {
        !value.is_empty()
            && name
                .strip_suffix(value)
                .is_some_and(|head| head.is_empty() || head.ends_with([':', '.', '-', '/']))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn author_string_matches_a_segment_suffix() {
        let src = "#mk(\"x\")\n#mk(\"outro\")\n#mk(\"b:x\")";
        let range = AuthorString::find("ns:b:x", src).expect("matches");
        assert_eq!(&src[range], "\"b:x\"");
        assert!(AuthorString::find("ns:intro", "#mk(\"tro\")").is_none());
        assert!(AuthorString::find("ns:x", "#mk(\"\")").is_none());
    }

    #[test]
    fn author_string_matches_a_label_literal() {
        let src = "#p(<whye>)\n";
        let range = AuthorString::find("idea:whye", src).expect("matches");
        assert_eq!(&src[range], "<whye>");
    }

    #[test]
    fn author_string_prefers_the_longer_literal() {
        let src = "#p(<x>) #p(\"b:x\")";
        let range = AuthorString::find("ns:b:x", src).expect("matches");
        assert_eq!(&src[range], "\"b:x\"");
    }

    #[test]
    fn author_string_tie_takes_the_first() {
        let src = "#a(\"x\") #b(\"x\")";
        assert_eq!(AuthorString::find("ns:x", src), Some(3..6));
    }

    #[test]
    fn resolve_falls_back_to_the_first_segment_suffix_match() {
        let mut index = LabelIndex::default();
        for name in [
            "idea:gammelli-daniele",
            "other:x-gammelli-daniele",
            "daniele",
        ] {
            index.by_name.insert(name.into(), index.labels.len());
            index.labels.push(CompiledLabel {
                name: name.into(),
                page: None,
                site: None,
            });
        }
        let name = |n: &str| index.resolve(n).map(|l| l.name.clone());
        assert_eq!(
            name("gammelli-daniele").as_deref(),
            Some("idea:gammelli-daniele")
        );
        assert_eq!(name("daniele").as_deref(), Some("daniele"));
        assert_eq!(name("niele"), None);
        assert_eq!(name(""), None);
        assert!(index.get("gammelli-daniele").is_none());
    }

    #[test]
    fn scanned_finds_labels_and_keeps_the_first_duplicate() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("a.typ"), "= A <a>\n").unwrap();
        std::fs::write(tmp.path().join("b.typ"), "= B <a> <b>\n").unwrap();
        let index = LabelIndex::scanned(
            tmp.path(),
            [
                ("a.typ", Some(&Handle::new("ha"))),
                ("gone.typ", Some(&Handle::new("gone"))),
                ("b.typ", None),
            ],
            &Buffers::default(),
        );
        let gone = index.get("gone").unwrap();
        assert_eq!(gone.page, Some(Handle::new("gone")));
        assert_eq!(gone.site.as_ref().unwrap().range, 0..0);
        assert!(index.get("b.typ").is_none());
        assert!(index.get("ha").is_some());
        let a = index.get("a").unwrap().site.clone().unwrap();
        assert_eq!((a.file, a.range), (PathBuf::from("a.typ"), 4..7));
        assert!(index.get("b").is_some());
        assert_eq!(index.iter().count(), 4);
    }
}
