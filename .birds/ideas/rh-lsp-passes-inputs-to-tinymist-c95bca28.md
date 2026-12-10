---
id: rh-lsp-passes-inputs-to-tinymist-c95bca28
short-id: c9
title: lsp passes [inputs] to tinymist
created-at: 2026-12-10T13:25:26+01:00
priority: 4
labels:
- fix-lsp-inputs
deps: []
closed: true
closed-at: 2026-12-10T13:27:35+01:00
---
## Problem

`rheo lsp` runs a tinymist child that compiles the editor's (synthesized) pages. That child gets `--input rheo-version=…` and, since the previous fix, `--package-path <root>/.rheo/lsp/packages`, but never the project's `[inputs]` table from `rheo.toml`. A project whose Typst code reads `sys.inputs` therefore fails in tinymist even though `rheo compile`/`rheo watch` succeed. Seen on `~/code/waterline/rookery`, whose `rheo.toml` has

```toml
[inputs]
cycle = "26-27"
theme = "gruvbox-dark-soft"
```

tinymist publishes on `_lib/lib.typ`: `assertion failed: no `cycle` input: build through rheo, which reads it from rheo.toml`, which also breaks everything downstream in tinymist's view of those pages (hover, tinymist completions, its own diagnostics).

## Solution

When the proxy rewrites the editor's `initialize` for the tinymist child inside a rheo project, append one `--input KEY=VALUE` pair to `initializationOptions.typstExtraArgs` per entry of the project's `[inputs]`, sorted by key for determinism. The values are already validated strings (reserved keys like `rheo-context`/`rheo-version` are rejected at config load, see `RESERVED_INPUT_KEY` in `crates/core/src/config/mod.rs`).

## Locate

Paths relative to the rheo project root (the flight). Each anchor confirmed with one hit at filing:

- Where the project-specific `initialize` rewrite happens, `crates/cli/src/lsp/proxy.rs`, method `page_message`: `rg -n 'Self::add_package_path\(&mut message, &project.package_path\(\)\)' crates/cli/src/lsp` — runs only when a project is open; `project` is a `&RheoProject` there.
- The pattern to copy, same file: `rg -n 'fn add_package_path\(message: &mut Value, dir: &Path\)' crates/cli/src/lsp` — gets-or-creates `initializationOptions` as an object and extends `typstExtraArgs`.
- The project-independent rewrite that adds `rheo-version` (leave it alone): `rg -n 'fn rewrite_initialize' crates/cli/src/lsp`.
- The inputs: `RheoConfig::inputs: HashMap<String, String>` (`rg -n 'pub inputs: HashMap<String, String>' crates/core/src`). Reach it from a `RheoProject` as `project.build().project().config.inputs` (`RheoProject::build` in `crates/cli/src/lsp/synth.rs`, `Build::project` in `crates/core/src/build.rs`, `ProjectConfig::config`). If that chain doesn't compile as written, find the equivalent accessor; do not re-read `rheo.toml` by hand.
- Integration-test file to extend: `crates/cli/tests/lsp_session.rs`; the test `tinymist_resolves_a_repo_backed_package` there is the model (it asserts on tinymist's own `source: "typst"` diagnostics through the real binary).

## Steps

1. Add `fn add_inputs(message: &mut Value, inputs: &HashMap<String, String>)` beside `add_package_path`, appending `"--input", "KEY=VALUE"` pairs in key order. If `inputs` is empty, change nothing.
2. Call it in `page_message` right after the `add_package_path` call.
3. Unit test in `proxy.rs`'s tests: given an `initialize` with and without existing `typstExtraArgs`, the result carries the pairs in sorted order and keeps prior args.
4. Integration test in `lsp_session.rs`: a project whose `rheo.toml` has `[inputs] greeting = "hi"` and a page containing `#assert(sys.inputs.at("greeting", default: none) == "nope", message: "greeting is " + repr(sys.inputs.at("greeting", default: none)))`; assert tinymist's diagnostics for that page include `greeting is "hi"`. (The assertion fires on purpose so the diagnostic proves the value arrived; copy how the existing test waits for diagnostics.)

## Non-goals

- Do not pass CLI `--input` values from a running `rheo watch` (the LSP has none).
- Do not re-send inputs to tinymist when `rheo.toml` changes during a session (initialize args are fixed for the child's lifetime); note it in the module docs as a known limitation, one sentence.
- Do not touch the router, `rewrite_initialize`, or package-path code.

## VERIFY

From the flight with `direnv exec /home/lox/code/_fcl/rheo <cmd>`:

1. `cargo test -p rheo --lib lsp::` passes, including the new unit test.
2. `cargo test -p rheo --test lsp_session` passes, including the new integration test (not skipped; tinymist is on PATH).
3. `just lint` clean; `just test` passes.

Touches: crates/cli/src/lsp/proxy.rs, crates/cli/tests/lsp_session.rs