# Spike: can one tinymist process serve two entrypoints?

**Verdict: NO. One tinymist 0.15.12 process cannot serve two addressable
entrypoints. It does hold a `primary` project plus a list of `dedicates`,
but the only code that creates a dedicate is the preview server, and every
language query runs against the primary: the line that would send one to a
dedicate is a `todo`. The lock-file route system is real and an LSP client
can switch it on, but it does not add a second entrypoint. It maps each file
to exactly one lock document, and it changes which entry the single primary
compiles. A query has no parameter that names an entrypoint, so the client
cannot choose between two. `rheo lsp` should run two tinymist children.**

## Setup

- Machine: `tinymist --version` reports **0.15.12**, not the 0.15.8 the
  earlier spikes and this bird were written against. All source below was
  read at tag `v0.15.12` (commit `918d5956`) over `gh api`, and every
  experiment ran against the 0.15.12 binary on `PATH`.
- Read first: `docs/lsp/diagnostics-source.md` ("What this means for the
  rewriting birds") and `docs/lsp/spikes/tinymist-overlay-main.md`.
- Driver: `docs/lsp/spikes/dedicates/drive.py`, copied from
  `docs/lsp/spikes/drive.py` (which is left untouched). The framing class is
  the same; `main()` is replaced by eight scenarios, each run in a fresh
  `tinymist lsp` process.
- Fixture: `docs/lsp/spikes/dedicates/fixture/`. Every file is real on disk,
  so the overlay-only recompile loop from `tinymist-recompile-loop.md`
  ("It can be stopped … give the pinned main file a real … placeholder on
  disk") cannot trigger.
  - `bundle.typ` is `#include "ch-a.typ"` then `#include "ch-b.typ"`. It
    stands in for the synthesized bundle root.
  - `bundle2.typ` holds the same two includes in reverse order. It is a
    second bundle-shaped document.
  - `ch-a.typ` is a heading labelled `<ch-a-sec>`, then `See @ch-b-sec.`
    It stands in for the vertebra being edited.
  - `ch-b.typ` is a heading labelled `<ch-b-sec>`, then `Back to @ch-a-sec.`
  - `other.typ` is a page that no lock document covers.
- **The probe.** Every scenario sends `textDocument/definition` on
  `@ch-b-sec` in `ch-a.typ`. The label exists only when `ch-b.typ` is in the
  same compile, so the answer shows which entrypoint served the query. A
  `Location` in `ch-b.typ` means the bundle answered. `null` means `ch-a.typ`
  was compiled alone. Diagnostics give the same signal for the primary
  compile: ``label `<ch-b-sec>` does not exist`` on `ch-a.typ` means
  `ch-a.typ` was the entry.
- **The lock files** were written by tinymist's own CLI,
  `tinymist compile --save-lock <entry>`, in the fixture directory. That
  command writes `tinymist.lock` and also the per-document
  `path-material.json` that routes are built from. The materials go under
  `$XDG_CACHE_HOME/tinymist/projects/…`, so the driver points
  `XDG_CACHE_HOME` at a throwaway temp dir and the machine's real
  `~/.cache` is never touched. `tinymist.lock` is deleted after each run.
- Logs: `dedicates/logs/run-all.log` holds the trimmed stdout and selected
  stderr lines for all eight scenarios. `dedicates/logs/<scenario>.traffic.log`
  holds every message the driver sent.

## Results at a glance

| Scenario | Setup | definition → | primary's diagnostics on ch-a |
| --- | --- | --- | --- |
| `pin-bundle` | `pinMain bundle.typ` | `ch-b.typ` line 1 | none |
| `pin-page` | `pinMain ch-a.typ` | `null` | `<ch-b-sec>` does not exist |
| `unpinned` | `didOpen ch-a.typ` only | `null` | `<ch-b-sec>` does not exist |
| `lock-unpinned` | `lockDatabase`; lock routes ch-a → bundle | `ch-b.typ` line 1 | none published |
| `lock-pin-page` | as above, then `pinMain ch-a.typ` | `ch-b.typ` line 1 | none published |
| `lock-two` | lock holds `bundle.typ` *and* `bundle2.typ` | `ch-b.typ` line 1, via `bundle2` only | none published |
| `lock-late` | `lockDatabase`, lock written after the first query | `null`, then `null` | `<ch-b-sec>` does not exist |
| `lock-split` | lock routes ch-a → bundle; primary `focusMain`'d on `other.typ` | `null` | n/a |

## Q1. Is there a client-side lever for a second concurrent entrypoint?

**No lever reaches a second entrypoint that answers queries. There are two
partial levers, and neither does this job.**

**(a) Dedicates exist, but only preview creates them, and queries never
reach them.** `LspProjectCompiler` does carry dedicates, and one is created
by `restart_dedicate`
(`crates/tinymist-project/src/compiler.rs:472`):

```rust
/// Restart a dedicate project.
pub fn restart_dedicate(&mut self, group: &str, entry: EntryState) -> Result<ProjectInsId> {
    let id = ProjectInsId(group.into());

    let verse = CompilerUniverse::<F>::new_raw(
        entry,
        self.primary.verse.features.clone(),
        Some(self.primary.verse.inputs().clone()),
        self.primary.verse.vfs().fork(),
        …
```

In the whole `tinymist` crate, that function has exactly one caller. It is
the preview tool, and it is reached only when a preview cannot register as
the primary (`crates/tinymist/src/tool/preview.rs:359`):

```rust
} else if let Some(entry) = entry {
    let id = self
        .restart_dedicate(&task_id, Some(entry))
        .map_err(internal_error)?;
```

`tinymist.doStartPreview` is advertised by this build (the driver logs
`doStartPreview advertised: True`). A client could therefore make a
dedicate, but only by starting a preview server with an HTTP listener, as a
side effect. And the query dispatcher never looks at one
(`crates/tinymist/src/lsp/query.rs:243`):

```rust
ServerInfo(_) => return self.collect_server_info(),
// todo: query on dedicate projects
_ => return self.query_on(query),
```

`query_on` always takes the primary's snapshot. That goes through
`ProjectState::query_snapshot` → `self.snapshot()` → `self.compiler.snapshot()`,
which is

```rust
/// Creates a snapshot of the primary project.
pub fn snapshot(&mut self) -> Arc<WorldComputeGraph<F>> {
    self.primary.snapshot()
}
```

(`crates/tinymist-project/src/compiler.rs`). A dedicate compiles, and its
results feed the preview. No hover or definition request is ever answered
from one. The source settles this, so no experiment was run.

**(b) The lock database is client-switchable, but it chooses the primary's
entry rather than adding one.** The setting `projectResolution:
"lockDatabase"` can be sent in `initializationOptions`
(`crates/tinymist/src/config.rs:440`, `assign_config!(entry_resolver.project_resolution
:= "projectResolution"?: ProjectResolutionKind)`). The driver sends it that
way in every `lock-*` scenario. The default is `SingleFile`. Under
`lockDatabase`, the lock only feeds `resolve_task`, which turns a file path
into one `TaskInputs` (`crates/tinymist/src/input.rs:301`):

```rust
#[cfg(feature = "lock")]
pub(crate) fn resolve_task(&mut self, path: ImmutPath) -> TaskInputs {
    let proj_input = matches!(
        self.entry_resolver().project_resolution,
        ProjectResolutionKind::LockDatabase
    )
    .then(|| {
        let resolution = self.route.resolve(&path)?;
        let lock = self.route.locate(&resolution)?;
        …
        let input = lock.get_document(project_id)?;
```

`resolve_task` has two consumers. One is `change_main_file`, which serves
`pinMain`, `focusMain` and implicit focus, and which retasks the **primary**
(`input.rs:191`, `let id = self.project.primary_id().clone();`). The other
is the per-query retask in `query_on`, covered under Q3. Neither creates a
second project. tinymist offers no LSP request or command that writes or
edits a lock. In the LSP, locks are written only as a side effect of
`tinymist.export*` (`crates/tinymist/src/task/export.rs:62-73`). Otherwise
they come from the CLI (`tinymist compile --save-lock`) or from a file
written by hand.

## Q2. Can `rheo lsp` write a `tinymist.lock` and get both entries served?

**It can write one, and tinymist reads it. But tinymist serves only one
entry per file, so a lock cannot make it serve two.**

- **The lock is picked up and it redirects queries.** In `lock-unpinned`,
  the lock was written by `tinymist compile --save-lock bundle.typ`. Opening
  `ch-a.typ` with no pin logged
  `resolved task with state: ".../ch-a.typ" -> Id("file:bundle.typ") -> … main: …"/bundle.typ"`,
  and the definition resolved into `ch-b.typ`. So a lock alone can make a
  vertebra's queries run against the bundle.
- **It also redirects the primary, and the per-file diagnostics are lost.**
  In the same run the primary was retasked to `bundle.typ`. Zero
  `publishDiagnostics` arrived, where `unpinned` reported the per-file
  ``label `<ch-b-sec>` does not exist`` error. In `lock-pin-page`, an
  explicit `pinMain ch-a.typ` was **also** rewritten to the bundle
  (`file pinned: ".../ch-a.typ"`, yet `the task of the primary is changing
  to … main: …"/bundle.typ"`), because `change_main_file` runs the pin path
  through `resolve_task_or` too. Once a vertebra is routed, it cannot be the
  entry in that process at all. That destroys the per-file half of the
  hybrid.
- **Two lock documents give one winner, not two entries.** In `lock-two`,
  the lock held both `bundle.typ` and `bundle2.typ`, each with a route and a
  material. Both materials list `ch-a.typ`. The route table came out as
  `".../ch-a.typ": Id("file:bundle2.typ")`, so the earlier route was
  overwritten. The cause is `calculate_routes`
  (`crates/tinymist/src/route.rs:180`), which flattens routes into a plain
  `path → Id` map with last-insert-wins. It computes the `priority` field
  and never uses it:

  ```rust
  for route in raw_routes.iter() {
      if let Some(material) = materials.get(&route.id) {
          for file in material.files.iter() {
              routes.insert(file.as_path().into(), route.id.clone());
          }
      }

      priorities.insert(route.id.clone(), route.priority);
  }

  Arc::new(routes)
  ```

- **Lock timing.** In `lock-late`, a lock written after startup was found
  on the next resolve. That is only because a lookup that misses is never
  cached (`resolve_at` returns early on `routes.get(leaf)?` before
  inserting). Once a lock directory has been cached by a hit, nothing in the
  LSP refreshes it: `ProjectRouteState::update_lock` has no caller in
  `crates/tinymist/src`. A `rheo lsp` that rewrites its lock while running
  would be serving stale routes.
- **Routes need more than the lock.** A route resolves a file only through a
  `path-material.json` under `$XDG_CACHE_HOME/tinymist/projects/<hash of
  lock dir>/…`, which lists that document's dependency files. Writing only a
  `tinymist.lock` routes nothing. In practice `rheo lsp` would have to shell
  out to `tinymist compile --save-lock`, or reproduce tinymist's
  `hash128`-keyed cache layout.

## Q3. With two entries, how does a query name the one it wants?

**It cannot. Neither LSP nor tinymist gives a request any field that names
a project.** A query carries only a document URI and a position. tinymist
derives everything else from those, in `query_on`
(`crates/tinymist/src/lsp/query.rs:248`):

```rust
let (mut snap, stat) = self
    .query_snapshot_with_stat(&query)
    .map_err(internal_error)?;
// todo: whether it is safe to inherit success_doc with changed entry
if !self.is_pinning() {
    let input = query
        .associated_path()
        .map(|path| self.resolve_task(path.into()))
        …
    if let Some(input) = input {
        snap = snap.task(input);
    }
}
```

The entry a query runs against is therefore a function of
(is the server pinned, the file's single lock route). It is never chosen
per request. `textDocument/definition` on `ch-a.typ` goes to the bundle
only if `ch-a.typ` is routed to the bundle for every query, and then the
same file can never be compiled on its own.

There is a further catch, and the `todo` above names it. The retasked
snapshot keeps the primary's `success_doc`
(`compiler.rs:825`, `success_doc: self.latest_success_doc.clone()`). Label
and reference lookups read that compiled document. `lock-split` isolates
the effect. The primary was manually focused on `other.typ` (`focusMain`
stops `didOpen` from refocusing it). The query on `ch-a.typ` was then
retasked to the bundle (`resolved task with state: ".../ch-a.typ" ->
Id("file:bundle.typ")`), and it **still returned `null`**. The label lookup
read `other.typ`'s compiled document, not the bundle's. `lock-late` shows
the same thing from the other direction: its second query resolved to
`bundle.typ` while the primary was `ch-a.typ`, and it returned `null`. So a
per-query retask cannot even be used to answer cross-page label queries
from a bundle that the primary is not compiling.

## Q4. Does `pinMain` operate per-server or per-document?

**Per-server. This confirms the suspicion in `diagnostics-source.md`.**
`pin_main_file` (`crates/tinymist/src/input.rs:198`) sets one server-wide
flag and retasks the one primary:

```rust
pub fn pin_main_file(&mut self, new_entry: Option<ImmutPath>) -> Result<()> {
    self.pinning_by_user = new_entry.is_some();
    let entry = new_entry
        .or_else(|| self.entry_resolver().resolve_default())
        .or_else(|| self.focusing.clone());

    self.change_main_file(entry).map(|_| ())
}
```

`pinning_by_user` is a `ServerState` field, and `is_pinning()`
(`crates/tinymist/src/server.rs:198`) reads it to switch off the per-query
retask for **every** document. The experiments agree. In `pin-bundle`, the
query on `ch-a.typ`, a document that is not the pinned file, was answered
by the pinned bundle. In `pin-page`, the same query was answered by
`ch-a.typ` alone. A pin names no document scope. It is "the server's entry
is X".

## What this means for the supervisor bird

**Run two tinymist children, as `diagnostics-source.md` directive 1
already says.** The fallback is now confirmed as the design, not a
placeholder.

- **Per-file child.** `pinMain` the vertebra being edited, backed by a real
  file on disk, to avoid the recompile loop. Its diagnostics are the ones
  forwarded to the author.
- **Bundle child.** `pinMain` the synthesized bundle root, also backed by a
  real file on disk. It answers only cross-page label queries
  (`<handle>` / `<handle.typ>`), which the proxy routes by label syntax as
  directive 3 describes. A pinned bundle child answers those correctly
  whichever vertebra the query names (`pin-bundle`).
- **Leave `projectResolution` at its default `singleFile` in both children,
  and never write a `tinymist.lock`.** Under `lockDatabase`, a vertebra
  routed to the bundle cannot be pinned as its own entry (`lock-pin-page`),
  and the per-file child would silently become a second bundle child. A
  stray `tinymist.lock` in an author's project, written by
  `tinymist compile --save-lock` or by VS Code's export, could do the same
  if the setting were ever switched on. Pin both children explicitly rather
  than relying on focus.
- **Do not try a one-process scheme built on preview dedicates or per-query
  retasks.** Dedicates are unreachable from queries (`todo: query on
  dedicate projects`). Per-query retasks keep the primary's compiled
  document, so cross-page labels come back `null` (`lock-split`). If a
  future tinymist resolves either `todo`, this spike is worth rerunning
  against that version.
