> Moved from the rheo-analyzer repository (freecomputinglab/rheo-analyzer) into rheo's `docs/lsp/`.

# Spike: overlay-only main in tinymist

**Verdict: YES — tinymist 0.15.8 accepts a main file that exists only as an
unsaved `textDocument/didOpen` overlay (a `file://` URI with no file behind it
on disk) as its compile entrypoint, via the `tinymist.pinMain`
`workspace/executeCommand`. Diagnostics from files that overlay-only main
`#include`s DO come back tagged with the included file's own URI, not
collapsed onto the entrypoint — but only for the *first* file where an error
is hit: tinymist stops compiling further includes at the first error, so a
bundle-root compile does not give you every vertebra's diagnostics in one
pass the way rheo's own compiler does. Whether the included files are
themselves open documents or read straight from disk makes no observable
difference. A third, unplanned-for finding: pinning an overlay-only main
put the server into a tight recompile loop, repeating the identical compile
roughly every 50ms for the full 10-second observation window, which is a
real operational cost the proxy design needs to budget for even though the
mechanism itself works.**

## Setup

- `tinymist` 0.15.8 on `PATH`, invoked as `tinymist lsp` (stdio, standard LSP
  `Content-Length` framing).
- `spikes/overlay-main/a.typ` and `spikes/overlay-main/b.typ`: real on-disk
  files, each with one deliberate `#undefined_variable_in_{a,b}` reference on
  line 4 (0-indexed line 4, character 1-24).
- `spikes/overlay-main/main.typ`: **never written to disk.** Its content
  (`#include "a.typ"\n#include "b.typ"\n`) is sent only via
  `textDocument/didOpen` with URI
  `file:///…/spikes/overlay-main/main.typ`.
- Driver: `spikes/overlay-main/drive.py`, a plain-stdlib Python LSP client
  (no libraries beyond `subprocess`/`json`/`threading`). It supports
  `--with-opens` (also `didOpen`s a.typ/b.typ) and `--lockfile` (writes a
  `tinymist.lock` instead of calling `pinMain` — not exercised, see below).

## What tinymist's own source says (read before running anything)

Rather than guess at the pin-main and lock-file mechanisms, I fetched the
real implementation from `Myriad-Dreamin/tinymist` via `gh api` before
writing the driver:

- `tinymist.pinMain` (`crates/tinymist/src/cmd.rs`) takes `args[0]` as an
  `Option<PathBuf>` and calls `pin_main_file`, which in turn calls
  `change_main_file` (`crates/tinymist/src/input.rs:175`). That function's
  only validity check is:

  ```rust
  if path.as_deref().is_some_and(|p| {
      let is_absolute = if cfg!(target_arch = "wasm32") { p.has_root() } else { p.is_absolute() };
      !is_absolute && !p.starts_with("/untitled")
  }) {
      return Err(error_once!("entry file must be absolute", ...));
  }
  ```

  It never checks the path exists on disk — only that it is absolute (or
  under the special `/untitled` prefix tinymist uses internally for VS
  Code-style `untitled:` buffers). This is why the spike targets a real
  absolute `file://` path with no backing file, rather than an `untitled:`
  URI: it is the more general case and the one the bird actually asked
  about.
- `did_open` (`crates/tinymist/src/lsp.rs:91`) creates a VFS source for
  whatever path the URI resolves to, disk-backed or not, before anything
  else happens — so the overlay is live the moment `didOpen` is sent.

## What was sent and what came back

Initialize succeeded and advertised `tinymist.pinMain` in
`executeCommandProvider.commands` (confirmed empirically, not just from
source). After `didOpen` on the overlay-only `main.typ`, the pin request:

```
workspace/executeCommand { "command": "tinymist.pinMain", "arguments": ["/…/spikes/overlay-main/main.typ"] }
→ { "jsonrpc": "2.0", "id": 2, "result": null }
```

`result: null` is success (an error would have come back as a JSON-RPC
`error` object, per `internal_error(...)` in `pin_document`). Diagnostics
then started arriving. A representative payload, verbatim from the run
(`spikes/overlay-main/drive.py` with default args, a.typ/b.typ **not**
opened as documents):

```json
{
  "diagnostics": [
    {
      "message": "unknown variable: undefined_variable_in_a",
      "range": { "start": { "line": 4, "character": 1 }, "end": { "line": 4, "character": 24 } },
      "relatedInformation": [
        {
          "location": {
            "uri": "file:///…/spikes/overlay-main/main.typ",
            "range": { "start": { "line": 0, "character": 1 }, "end": { "line": 0, "character": 16 } }
          },
          "message": "while including `a.typ`"
        }
      ],
      "severity": 1,
      "source": "typst"
    }
  ],
  "uri": "file:///…/spikes/overlay-main/a.typ"
}
```

The **outer `uri`** — the field `publishDiagnostics` uses to say which
document this report is about — is `a.typ`, not `main.typ`. The entrypoint
only shows up inside `relatedInformation`, pointing back at the `#include`
site with the message `"while including \`a.typ\`"`. This is exactly what
question 2 of the bird asked for: **diagnostics are attributed to the
included file, with the entrypoint retained as context, not collapsed onto
the entrypoint's own `FileId`.**

## The catch: only the first error surfaces

The identical diagnostic above repeated (196 times over the 10-second
collection window — see "the busy-loop" below) and **`b.typ`'s error never
appeared**, in either the default run or `--with-opens`. To rule out that
`b.typ` was somehow unreachable, I swapped the include order
(`#include "b.typ"` first, `#include "a.typ"` second) using the same
driver's `main()` with `MAIN_CONTENT` overridden. Result: **only `b.typ`'s
diagnostic came back this time**, at the same line/character, with
`relatedInformation` reading `"while including \`b.typ\`"`. So it is not
that one file is special — it is that **tinymist/typst stops compiling
further `#include`s once it hits an error in the current one**, at least
for the "unknown variable" class of error used here. A bundle-root compile
in tinymist therefore does not give "every vertebra's diagnostics in one
pass" the way `DiagnosticReport::resolve` does inside rheo's own compiler —
it gives the *first* fault, full stop, until that one is fixed and the file
recompiles.

This directly qualifies open question 2 from `docs/spike.md`: pinning the
bundle root does tag diagnostics per included vertebra rather than
collapsing everything onto the main file's `FileId`, but only one vertebra's
worth of diagnostics is visible at a time when errors are present — the
proxy cannot rely on a single bundle compile to surface a project's full
error set the way `rheo compile` does.

## Open documents vs disk-only: no observed difference

Running with `--with-opens` (a.typ and b.typ also sent via `didOpen`, in
addition to existing on disk) produced byte-for-byte the same diagnostic
shape, same `uri` fields, same first-error-only behavior. Whether an
included file is a live overlay or read straight off disk did not change
anything observable here.

## The busy-loop (unplanned finding)

With the overlay-only main pinned, tinymist's stderr showed the same
compile re-running continuously:

```
[…] tinymist_project::compiler] /…/main.typ: compilation failed with 1 warnings and errors in 200.775µs
[…] tinymist_project::compiler] /…/main.typ: compilation failed with 1 warnings and errors in 172.994µs
[…] tinymist_project::compiler] /…/main.typ: compilation failed with 1 warnings and errors in 215.472µs
… (196 total publishDiagnostics notifications, and a matching run of
   "compilation failed" log lines, spread across the full 10-second window)
```

That is roughly one recompile every ~50ms, indefinitely, for a document
that never changed. It happened in every run (default, `--with-opens`, and
the swapped-order probe), so it is tied to the main file being an overlay
with no disk backing, not to anything else in the setup. This looks like a
watch/reconciliation loop (`tinymist_project::watch::NotifyActor` appears
in the shutdown log) that keeps re-triggering because it can never observe
a settled mtime/existence state for a path that isn't really there. Each
individual compile is cheap (~100-250µs here, a two-line document), but at
project scale — and especially given `docs/spikes/rookery-compile-profile.md`'s
12-second cold-compile baseline for `rookery` — a continuous ~20Hz recompile
loop against a real project is not something to build the proxy design
around without first understanding and damping it. This needs its own
follow-up spike before the design in `docs/spike.md` is finalized; treat it
as a known unknown, not a blocker to the yes/no verdict above.

## The lockfile route: not exercised

Since `tinymist.pinMain` worked outright, the `tinymist.lock`
(`ProjectInput { root, main, inputs }`, schema `0.1.0-beta0`) fallback in
step 5 of the bird was not needed and was not tried. `drive.py --lockfile`
writes a plausible `tinymist.lock` (present in the script for completeness)
but its effect was not observed empirically — this is an explicit gap, not
a finding either way.

## Answers to `docs/spike.md`'s open question 1 and part of 2

1. **Will tinymist accept a pinned main file that exists only as an unsaved
   overlay, with no disk backing?** Yes, confirmed empirically via
   `tinymist.pinMain`.
2. **Does pinning the bundle root give diagnostics tagged per included
   vertebra, or does everything collapse onto the main file's `FileId`?**
   Tagged per included vertebra — but only up to the first error found
   during that compile; subsequent includes are not evaluated at all once
   one fails. The proxy cannot treat one bundle compile as "the full
   diagnostic set for the project" the way it hoped; either the design
   needs a different strategy for multi-file error collection (per-file
   compiles for diagnostics, bundle compile only for cross-references?), or
   this needs its own follow-up spike.

Questions 3 (completion scoping), 4 (latency at `rookery` scale — now
compounded by the busy-loop finding), and 5 (inlined-literal typecheck) are
unanswered; this spike only exercised diagnostics.
