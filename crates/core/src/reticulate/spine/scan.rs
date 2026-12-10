use super::SpineScan;
use super::tree::SpineNode;
use crate::reticulate::handle::Handle;
use crate::util::path::to_forward_slash;
use crate::{RHEO_DIR, Result, RheoError, TYP_EXT};
use globset::{Glob, GlobBuilder, GlobSet, GlobSetBuilder};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Compile one glob pattern with `literal_separator` (so `*` doesn't cross
/// `/` while `**` still descends), wrapping a compile failure as a
/// project-config error naming the pattern and `context` (a noun phrase
/// ending in "glob", e.g. "exclude glob", "spine include glob").
pub(super) fn compile_glob(pattern: &str, context: &str) -> Result<Glob> {
    GlobBuilder::new(pattern)
        .literal_separator(true)
        .build()
        .map_err(|e| RheoError::project_config(format!("invalid {context} '{pattern}': {e}")))
}

impl SpineScan {
    /// Compile exclude globs into a path-aware [`GlobSet`] (matched against
    /// content_dir-relative, forward-slashed paths). `literal_separator` keeps
    /// `*` from crossing `/` while `**` still descends, matching the documented
    /// exclude semantics.
    pub(super) fn build_exclude_set(exclude: &[String]) -> Result<GlobSet> {
        let mut builder = GlobSetBuilder::new();
        for g in exclude {
            builder.add(compile_glob(g, "exclude glob")?);
        }
        builder
            .build()
            .map_err(|e| RheoError::project_config(format!("invalid exclude globs: {}", e)))
    }

    /// Return `true` if `path` (relative to `content_dir`) matches any exclude glob.
    fn is_excluded(content_dir: &Path, path: &Path, exclude: &GlobSet) -> bool {
        let rel = path.strip_prefix(content_dir).unwrap_or(path);
        exclude.is_match(to_forward_slash(rel))
    }

    /// Read a directory's entries sorted by filename, for deterministic scan
    /// order. With `skip_rheo_dir`, skips [`RHEO_DIR`], which is rheo's, not the
    /// project's, and only ever sits at the top of a scan; a nested one and
    /// other dot-entries are deliberately still walked.
    fn read_sorted_entries(dir: &Path, skip_rheo_dir: bool) -> Result<Vec<fs::DirEntry>> {
        let mut entries: Vec<fs::DirEntry> = fs::read_dir(dir)
            .map_err(|e| {
                RheoError::project_config(format!("failed to read dir '{}': {}", dir.display(), e))
            })?
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name() != RHEO_DIR || !skip_rheo_dir)
            .collect();
        entries.sort_by_key(|e| e.file_name());
        Ok(entries)
    }

    /// Returns `true` if `path` has the `.typ` extension.
    fn is_typ_file(path: &Path) -> bool {
        path.extension().and_then(|e| e.to_str()) == Some(&TYP_EXT[1..])
    }

    /// Every `.typ` file under `dir`, recursively, in the same sorted pre-order
    /// the spine scan walks. A missing directory yields nothing.
    ///
    /// Deliberately unfiltered — no `exclude`, no marrow skip, no sections: it
    /// answers "what Typst does this project contain" (which packages it
    /// imports, where its content root is), not "what belongs to the spine".
    /// One walker for both questions, so they cannot drift apart.
    pub fn typ_files(dir: &Path) -> Result<Vec<PathBuf>> {
        let mut files = Vec::new();
        if dir.is_dir() {
            Self::collect_typ_files(dir, true, &mut files)?;
        }
        Ok(files)
    }

    fn collect_typ_files(dir: &Path, top: bool, files: &mut Vec<PathBuf>) -> Result<()> {
        for entry in Self::read_sorted_entries(dir, top)? {
            let path = entry.path();
            if path.is_dir() {
                Self::collect_typ_files(&path, false, files)?;
            } else if Self::is_typ_file(&path) {
                files.push(path);
            }
        }
        Ok(())
    }

    /// Register `path` as the next vertebra in `files` and build its leaf
    /// [`SpineNode`] (segment derived from the file stem, no children).
    fn push_typ_leaf(path: &Path, files: &mut Vec<PathBuf>) -> SpineNode {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let idx = files.len();
        files.push(path.to_path_buf());
        SpineNode::leaf(Handle::sanitize_segment(stem), idx)
    }

    /// Scan one directory, recursing into subdirectories. Returns the child
    /// node list for `dir`; pushes discovered files into `files` in pre-order.
    /// `synthesized` collects the `files` index of every landing page this
    /// scan synthesized (see [`Self::scan_subdir`]) rather than found on disk.
    pub(super) fn scan_dir(
        content_dir: &Path,
        dir: &Path,
        exclude: &GlobSet,
        auto_index: bool,
        files: &mut Vec<PathBuf>,
        synthesized: &mut HashSet<usize>,
    ) -> Result<Vec<SpineNode>> {
        let mut nodes = Vec::new();

        for entry in Self::read_sorted_entries(dir, true)? {
            let path = entry.path();

            if Self::is_excluded(content_dir, &path, exclude) {
                continue;
            }

            if path.is_dir() {
                if let Some(node) =
                    Self::scan_subdir(content_dir, &path, exclude, auto_index, files, synthesized)?
                {
                    nodes.push(node);
                }
            } else if Self::is_typ_file(&path) {
                // Root-level index.typ is a normal leaf; only nested dirs treat
                // it as a landing page (handled in scan_subdir).
                nodes.push(Self::push_typ_leaf(&path, files));
            }
        }

        Ok(nodes)
    }

    /// Scan a subdirectory, deciding whether it has a landing page (clickable
    /// node) or not (group node). Returns `None` if the subtree contains no
    /// `.typ` files after exclusion (pruned). With no real landing file and
    /// `auto_index` on, a directory that still has children after exclusion
    /// gets a synthesized one instead of becoming a group — see
    /// [`Self::scan_dir`]'s `synthesized` parameter.
    fn scan_subdir(
        content_dir: &Path,
        dir: &Path,
        exclude: &GlobSet,
        auto_index: bool,
        files: &mut Vec<PathBuf>,
        synthesized: &mut HashSet<usize>,
    ) -> Result<Option<SpineNode>> {
        let dirname = dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();

        // Excluded once, up front — the children loop below reads this same
        // pre-filtered list. `unfiltered_entries` is kept alongside it only to
        // tell an excluded landing file apart from a genuinely absent one.
        let unfiltered_entries: Vec<PathBuf> = Self::read_sorted_entries(dir, false)?
            .into_iter()
            .map(|e| e.path())
            .collect();
        let entries: Vec<PathBuf> = unfiltered_entries
            .iter()
            .filter(|p| !Self::is_excluded(content_dir, p, exclude))
            .cloned()
            .collect();

        // Find the landing file: prefer index.typ, else <dirname>.typ.
        let index_name = format!("index{}", TYP_EXT);
        let named_name = format!("{}{}", dirname, TYP_EXT);
        let named = |haystack: &[PathBuf], name: &str| {
            haystack
                .iter()
                .find(|p| p.file_name().and_then(|n| n.to_str()) == Some(name))
                .cloned()
        };
        let landing_path = named(&entries, &index_name).or_else(|| named(&entries, &named_name));
        // True when a landing file exists but exclude filtered it out, so
        // auto_index below fills only an absence, never an exclusion.
        let landing_excluded = landing_path.is_none()
            && (named(&unfiltered_entries, &index_name).is_some()
                || named(&unfiltered_entries, &named_name).is_some());

        let landing_idx = landing_path.as_ref().map(|landing| {
            let idx = files.len();
            files.push(landing.clone());
            idx
        });

        // Recurse for children, skipping the landing file itself.
        let mut children = Vec::new();
        for path in &entries {
            if Some(path) == landing_path.as_ref() {
                continue;
            }

            if path.is_dir() {
                if let Some(node) =
                    Self::scan_subdir(content_dir, path, exclude, auto_index, files, synthesized)?
                {
                    children.push(node);
                }
            } else if Self::is_typ_file(path) {
                children.push(Self::push_typ_leaf(path, files));
            }
        }

        let segment = Handle::sanitize_segment(&dirname);
        Ok(match landing_idx {
            Some(idx) => Some(SpineNode::landing(segment, idx, children)),
            // Empty subtree after exclusion/pruning: drop the whole node,
            // regardless of auto_index — a page listing nothing is worse than
            // no page.
            None if children.is_empty() => None,
            // No real landing file, but the directory still has children:
            // synthesize one at the notional `<dir>/index.typ` path, so every
            // downstream derivation (handle, output path) comes out identical
            // to what a real, empty index.typ would have produced — except
            // the title, which names the directory rather than reading
            // "Index" (there is no file for an author to override it in).
            // auto_index fills an absence, not an exclusion.
            None if auto_index && !landing_excluded => {
                let idx = files.len();
                files.push(dir.join(&index_name));
                synthesized.insert(idx);
                Some(SpineNode::landing(segment, idx, children))
            }
            None => Some(SpineNode::group(
                segment,
                Self::prettify(&dirname),
                children,
            )),
        })
    }

    /// Derive a group title from a directory name: strip a leading numeric
    /// order prefix (e.g. `01-`, `1_`), replace `-`/`_` with spaces, and Title
    /// Case each word.
    pub(super) fn prettify(dirname: &str) -> String {
        let digits_end = dirname.find(|c: char| !c.is_ascii_digit()).unwrap_or(0);
        let stripped = if digits_end > 0 && dirname[digits_end..].starts_with(['-', '_']) {
            &dirname[digits_end + 1..]
        } else {
            dirname
        };

        stripped
            .split(['-', '_'])
            .filter(|w| !w.is_empty())
            .map(|w| {
                let mut chars = w.chars();
                match chars.next() {
                    Some(first) => {
                        first.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase()
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MARROW_FILE;
    use crate::reticulate::spine::{create_test_dir_with_files, find_node};

    /// The project-wide enumeration answers a different question from the spine
    /// scan: it keeps the marrow file and anything `exclude` would drop, because
    /// a package imported from one of those still contributes assets.
    #[test]
    fn typ_files_are_sorted_and_unfiltered() {
        let temp = create_test_dir_with_files(&[
            "intro.typ",
            "drafts/wip.typ",
            "guide/a.typ",
            MARROW_FILE,
            "notes.md",
        ]);
        let root = temp.path();

        let files = SpineScan::typ_files(root).unwrap();
        let rel: Vec<String> = files
            .iter()
            .map(|f| to_forward_slash(f.strip_prefix(root).unwrap()))
            .collect();
        assert_eq!(
            rel,
            vec![MARROW_FILE, "drafts/wip.typ", "guide/a.typ", "intro.typ"]
        );
    }

    #[test]
    fn typ_files_of_missing_dir_is_empty() {
        let temp = create_test_dir_with_files(&["a.typ"]);
        let files = SpineScan::typ_files(&temp.path().join("nope")).unwrap();
        assert!(files.is_empty());
    }

    #[test]
    fn scan_nested_tree_with_landing_pages() {
        let temp = create_test_dir_with_files(&[
            "index.typ",
            "intro.typ",
            "guide/index.typ",
            "guide/a.typ",
            "guide/b.typ",
            "guide/deep/x.typ",
        ]);

        // auto_index off: this fixture's own point is real landing pages, not
        // synthesis, and `deep` (no landing file of its own) must stay a group.
        let result = SpineScan::run(temp.path(), &[], false).unwrap();
        assert_eq!(result.files.len(), 6);

        let guide = find_node(&result.tree, "guide");
        assert!(guide.vertebra().is_some());
        assert_eq!(guide.segment, "guide");

        let a = find_node(&guide.children, "a");
        assert!(a.vertebra().is_some());
        let _b = find_node(&guide.children, "b");

        let deep = find_node(&guide.children, "deep");
        assert!(deep.vertebra().is_none());
        let x = find_node(&deep.children, "x");
        assert!(x.vertebra().is_some());
    }

    #[test]
    fn scan_dir_without_index_is_group_node_when_auto_index_off() {
        let temp = create_test_dir_with_files(&["extras/note.typ"]);
        let result = SpineScan::run(temp.path(), &[], false).unwrap();

        let extras = find_node(&result.tree, "extras");
        assert!(extras.vertebra().is_none());
        assert_eq!(extras.title(), Some("Extras"));
    }

    /// The default: a directory with children and no landing file gets a
    /// synthesized one instead of a non-clickable group, path-derived exactly
    /// as a real, empty `extras/index.typ` would have been.
    #[test]
    fn scan_dir_without_index_synthesizes_landing_when_auto_index_on() {
        let temp = create_test_dir_with_files(&["extras/note.typ"]);
        let result = SpineScan::run(temp.path(), &[], true).unwrap();

        let extras = find_node(&result.tree, "extras");
        let idx = *extras
            .vertebra()
            .expect("extras must get a synthesized landing page");
        assert!(result.files[idx].ends_with("extras/index.typ"));
        assert!(result.synthesized.contains(&idx));

        let note = find_node(&extras.children, "note");
        assert!(note.vertebra().is_some());
    }

    /// Excluding a directory's landing file is a coherent request for "no page
    /// here", not an absence for auto_index to fill — it must yield a group
    /// node, not a synthesized replacement at the excluded path.
    #[test]
    fn scan_dir_with_excluded_index_stays_group_node_when_auto_index_on() {
        let temp = create_test_dir_with_files(&["extras/index.typ", "extras/note.typ"]);
        let result = SpineScan::run(temp.path(), &["extras/index.typ".to_string()], true).unwrap();

        let extras = find_node(&result.tree, "extras");
        assert!(extras.vertebra().is_none());
        assert_eq!(extras.title(), Some("Extras"));
    }

    /// An empty directory (no `.typ` files after exclusion) is dropped
    /// entirely either way — a page listing nothing is worse than no page.
    #[test]
    fn scan_empty_dir_yields_nothing_regardless_of_auto_index() {
        let temp = create_test_dir_with_files(&["empty/skip.typ", "keep.typ"]);
        for auto_index in [true, false] {
            let result =
                SpineScan::run(temp.path(), &["empty/**".to_string()], auto_index).unwrap();
            assert!(result.tree.iter().all(|n| n.segment != "empty"));
        }
    }

    /// A language server's support files under `.rheo/lsp/` must not become
    /// vertebrae, nor count as the project's own Typst.
    #[test]
    fn scan_and_typ_files_ignore_rheo_dir() {
        let temp = create_test_dir_with_files(&["index.typ", "guide/a.typ", ".other/b.typ"]);
        let root = temp.path();
        let before = SpineScan::run(root, &[], true).unwrap();
        let typ_before = SpineScan::typ_files(root).unwrap();

        for file in ["typ/rheo.typ", "typ/metadata.typ"] {
            let path = root.join(crate::LSP_SUPPORT_DIR).join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, "").unwrap();
        }
        let after = SpineScan::run(root, &[], true).unwrap();

        assert_eq!(after.files, before.files);
        assert_eq!(format!("{:?}", after.tree), format!("{:?}", before.tree));
        assert_eq!(SpineScan::typ_files(root).unwrap(), typ_before);
        assert!(typ_before.iter().any(|p| p.ends_with(".other/b.typ")));
    }

    #[test]
    fn nested_rheo_dir_is_still_scanned() {
        let temp = create_test_dir_with_files(&["index.typ", "guide/.rheo/x.typ"]);
        let root = temp.path();
        let typ = SpineScan::typ_files(root).unwrap();
        assert!(typ.iter().any(|p| p.ends_with("guide/.rheo/x.typ")));
        let run = SpineScan::run(root, &[], true).unwrap();
        assert!(run.files.iter().any(|p| p.ends_with("guide/.rheo/x.typ")));
    }

    /// Marrow is emitted at the bundle root, outside every document, so the
    /// scan must never turn it into a vertebra of its own.
    #[test]
    fn scan_skips_marrow_file() {
        let temp = create_test_dir_with_files(&["index.typ", ".marrow.typ"]);
        let result = SpineScan::run(temp.path(), &[], true).unwrap();

        assert_eq!(result.files.len(), 1, "only index.typ is a vertebra");
        assert!(
            result
                .files
                .iter()
                .all(|p| p.file_name().unwrap() != MARROW_FILE),
            ".marrow.typ must not be scanned as a vertebra"
        );
    }

    /// Only the marrow file directly under `content_dir` is special — that is
    /// the one rheo reads and inlines. A same-named file in a subdirectory is
    /// an ordinary vertebra, so it stays visible rather than silently vanishing
    /// from both the spine and the bundle root.
    #[test]
    fn scan_keeps_a_nested_marrow_named_file_as_a_vertebra() {
        let temp = create_test_dir_with_files(&["index.typ", ".marrow.typ", "sub/.marrow.typ"]);
        // auto_index off: `sub` has one child (the nested marrow-named file)
        // and no landing file of its own — irrelevant to what this test pins.
        let result = SpineScan::run(temp.path(), &[], false).unwrap();

        assert_eq!(
            result.files.len(),
            2,
            "expected index.typ and sub/.marrow.typ, got {:?}",
            result.files
        );
        assert!(
            result.files.iter().any(|p| p.ends_with("sub/.marrow.typ")),
            "a nested marrow-named file must remain a vertebra"
        );
        assert!(
            !result
                .files
                .iter()
                .any(|p| p.ends_with("index.typ") && p.parent().unwrap().ends_with("sub")),
            "sanity: no stray nesting"
        );
    }

    /// The marrow filename is configurable, so the scan must skip whatever the
    /// project named it — and treat the default name as an ordinary vertebra
    /// once it no longer is the marrow.
    #[test]
    fn scan_skips_the_configured_marrow_file() {
        let temp = create_test_dir_with_files(&["index.typ", "bundle-root.typ"]);
        let result =
            SpineScan::run_with_marrow(temp.path(), &[], "bundle-root.typ", true, None).unwrap();

        assert_eq!(result.files.len(), 1, "only index.typ is a vertebra");
        assert!(
            result
                .files
                .iter()
                .all(|p| p.file_name().unwrap() != "bundle-root.typ"),
            "the configured marrow file must not be scanned as a vertebra"
        );
    }

    #[test]
    fn scan_numeric_prefix_dir_title() {
        let temp = create_test_dir_with_files(&["01-basics/setup.typ"]);
        // auto_index off: this test pins the group-title prettify path, which
        // only applies to a group node.
        let result = SpineScan::run(temp.path(), &[], false).unwrap();

        let basics = find_node(&result.tree, "01-basics");
        assert_eq!(basics.title(), Some("Basics"));
    }

    #[test]
    fn scan_exclude_prunes_subtree() {
        let temp = create_test_dir_with_files(&["drafts/wip.typ", "keep.typ"]);
        let result = SpineScan::run(temp.path(), &["drafts/**".to_string()], true).unwrap();

        assert!(result.tree.iter().all(|n| n.segment != "drafts"));
        assert!(result.tree.iter().any(|n| n.segment == "keep"));
        assert_eq!(result.files.len(), 1);
    }

    #[test]
    fn scan_empty_after_exclude_errors() {
        let temp = create_test_dir_with_files(&["only.typ"]);
        let result = SpineScan::run(temp.path(), &["only.typ".to_string()], true);
        match result {
            Err(e) => assert!(e.to_string().contains("need at least one .typ file")),
            Ok(_) => panic!("expected empty-scan error"),
        }
    }
}
