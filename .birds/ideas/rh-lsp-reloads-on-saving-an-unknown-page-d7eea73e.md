---
id: rh-lsp-reloads-on-saving-an-unknown-page-d7eea73e
short-id: d7
title: lsp reloads on saving an unknown page
created-at: 2026-12-10T12:00:23+01:00
priority: 3
labels:
- fix-lsp-new-page
deps: []
closed: true
closed-at: 2026-12-10T12:05:40+01:00
---
## Problem

`rheo lsp` decides which files are pages once, when it opens the project (the spine), and adds a page created later only when the editor sends `workspace/didChangeWatchedFiles` with a Created change. It asks for those with a dynamic `client/registerCapability` (`"rheo-watch-pages"`), but editors may refuse: Neovim 0.12 on Linux advertises `workspace.didChangeWatchedFiles.dynamicRegistration = false` unless configured otherwise. Then a page the author creates in the editor (`:e nest/new.typ`, type `#idea(<x>)[…]`, `:w`) is never synthesized: it is passed through to tinymist raw, without rheo's injected prefix, and shows `unknown variable: idea` until the language server restarts. Reproduced on waterline/rookery on 2026-12-10.

## Solution

Treat saving (or opening) a `.typ` file that exists on disk under the content directory, but is not on the spine, as if the editor had reported it Created: reload the project exactly as `reload_on_watched_files` already does for a Created change, which re-sends every open document (the new one included, now synthesized) as `didChange`. Remember paths that are still not pages after a reload (excluded by `[spine] exclude`, e.g. `_lib/**` or a `template.typ`) so saving them does not reload every time; forget that set whenever the project is reloaded for any other reason.

An unsaved buffer that does not exist on disk stays unsynthesized until its first save; that is accepted (the build reads pages from disk).

## Locate

Paths relative to the rheo project root (the flight path). Anchors each confirmed with one hit at filing time:

- The existing reload, `crates/cli/src/lsp/proxy.rs`, method `reload_on_watched_files` on the editor session (~line 454): `rg -n 'fn reload_on_watched_files' crates/cli/src/lsp`. It returns `Vec<Value>` of `didChange` messages; on success it calls `project.reloaded()`, reopens the `ProjectChecker`, `seed_labels`, `self.documents.resend(&new)`, stores the new project, and calls `check_open_pages`.
- Its call site in the editor-input loop (~line 146): `rg -n 'resent.extend\(session.reload_on_watched_files' crates/cli/src/lsp` — runs after the message itself was forwarded to the page child.
- The watched-change predicate, `crates/cli/src/lsp/proxy/reload.rs`, `WatchedChanges::requires_reload`, and helper `file_uri_path`: `rg -n 'pub fn requires_reload' crates/cli/src/lsp`.
- Page membership, `crates/cli/src/lsp/synth.rs`, `RheoProject::has_page(&self, rel_path: &str)`: `rg -n 'pub fn has_page' crates/cli/src/lsp`. Paths are relative to `project.content_dir()`.
- URI → content-relative path, `crates/cli/src/lsp/proxy/documents.rs`, `OpenDocument::rel_path(project, uri) -> Option<String>` (private `fn rel_path`, ~line 284): `rg -n 'fn rel_path\(project: &RheoProject' crates/cli/src/lsp`. It returns `None` for non-`.typ` or outside-content paths. Make it `pub(super)` (or move a copy) if needed.
- Existing test to model the new one on, `proxy.rs` tests: `rg -n 'fn a_created_page_resends_open_pages_and_a_modified_one_does_not' crates/cli/src/lsp` — uses helpers `open_page()` and `watched(path, kind)`.

## Steps

1. Factor the body of `reload_on_watched_files` after its "should we reload" check into a private method, e.g. `fn reload_project(&mut self) -> Vec<Value>`, unchanged in behaviour. `reload_on_watched_files` keeps its check and calls it.
2. Add a field to the session, `not_pages: HashSet<String>` (content-relative paths), cleared inside `reload_project` before reloading.
3. Add `fn reload_on_unknown_page(&mut self, message: &Value) -> Vec<Value>`: when `method` is `textDocument/didSave` or `textDocument/didOpen`, a project is open, `params.textDocument.uri` maps through `rel_path` to `Some(rel)`, `!project.has_page(&rel)`, `rel` is not the prelude (`project.prelude_rel() != Some(&rel)`), `rel` is not in `not_pages`, and `project.page_path(&rel)` is a file on disk → call `reload_project()`. Afterwards, if the reloaded project still lacks `rel` (`!has_page`), insert `rel` into `not_pages` (after the clear in step 2). Otherwise return empty.
4. At the call site, extend `resent` with `session.reload_on_unknown_page(&message)` next to `reload_on_watched_files`.
5. Tests in `proxy.rs`'s test module:
   - `saving_a_new_page_resends_it_synthesized`: `open_page()`, write `content/b.typ` on disk, open it in the session (send a `didOpen` through whatever the existing tests use, e.g. `page_message`) — or just send `didSave` for it — and assert the returned messages include a `didChange` for b's URI whose text contains `"rheo-context"`.
   - `saving_an_excluded_file_reloads_once`: add a `[spine] exclude = ["skip.typ"]` (check the `rheo.toml` shape the `open_page` fixture writes, and the `exclude` syntax used in `crates/core` tests: `rg -n 'exclude = \[' crates/core/src | head`), write `content/skip.typ`, send `didSave` twice; first returns a reload (non-empty, or observe the reload some other way), second returns empty.
   - `saving_a_known_page_does_not_reload`: `didSave` of the already-open page returns empty.

## Non-goals

- Do not change `requires_reload`, the watcher registration, or how `didChangeWatchedFiles` is handled.
- Do not synthesize pages that are not on disk.
- Do not touch `crates/cli/src/lsp/mod.rs` or `router.rs` (another bird is changing them).

## VERIFY

From the flight directory: `direnv exec /home/lox/code/_fcl/rheo <cmd>`.

1. `cargo test -p rheo --lib lsp::` passes, including the three new tests.
2. `just lint` clean; `just test` passes.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/proxy/documents.rs