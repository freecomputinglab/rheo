---
id: rh-tinymist-pages-compile-with-html-8e3423ff
short-id: '8e3'
title: tinymist pages compile with html
created-at: 2026-12-31T14:53:23+01:00
priority: 3
labels:
- fix-lsp-package-diagnostics
deps: []
closed: true
closed-at: 2026-12-31T15:00:54+01:00
---
# Compiles tinymist's pages with the html feature

Goal: the tinymist child that `rheo lsp` spawns compiles with Typst's `html` feature enabled, as rheo's own world does, so a page whose prelude uses `html.elem(…)` evaluates past the prelude instead of failing with `unknown variable: html`.

Touches: crates/cli/src/lsp/proxy.rs

## Background

- rheo's compile world enables the feature: `rg -n '.with_features\(\[Feature::Html' crates` — one hit, crates/core/src/world.rs:286 (`Feature::Html` and `Feature::Bundle`).
- `rheo lsp` configures tinymist by rewriting the editor's `initialize` options' `typstExtraArgs` in crates/cli/src/lsp/proxy.rs: `fn add_package_path` (`rg -n 'let ours = \[json!\("--package-path"' crates`, one hit, ~line 806) adds `--package-path <dir>`; `fn add_inputs` (`rg -n 'format!\("\{k\}=\{\}", inputs\[k\]\)' crates`, one hit, ~line 841) adds the `--input k=v` pairs; `fn rewrite_initialize` (`rg -n 'theirs.extend\(\[json!\("--input"\), json!\(version\)\]\)' crates`, one hit, ~line 1044) adds `rheo-version`. Nothing passes a features flag (`rg -n 'features' crates/cli/src/lsp` finds only a comment).
- Observed on the waterline project: opening any page publishes `unknown variable: html` on `_lib/template.typ` (`#let _command-palette = html.elem(`), and the page body is never evaluated, so tinymist reports nothing on the page itself.
- tinymist's `typstExtraArgs` are parsed as its `CompileOnceArgs`. That struct carries "Enable in-development features that may be changed or removed at any time" with env `TYPST_FEATURES` (found in the tinymist 0.15.14 binary's strings), but `tinymist compile --help` does not list the flag, so **the exact flag spelling accepted inside `typstExtraArgs` is unverified**. `typst compile --help` spells it `--features <FEATURES>` with values `html, bundle, a11y-extras`.

## Steps

1. Add `--features html,bundle` to `typstExtraArgs`, in the same style as `add_package_path` (append if absent; if the editor already supplied a `--features` value, replace it with ours, as `add_package_path` replaces an editor `--package-path`). Call it next to the existing call `Self::add_package_path(&mut message, &project.package_path());` (`rg -n 'Self::add_package_path\(' crates`, one hit, proxy.rs ~line 617).
2. Check it takes effect: build (`cargo build`), then in a temp dir make a `rheo.toml` (copy one from `tests/` — `rg -l '^version' tests --glob rheo.toml | head -1`) and a page `a.typ` containing `#let x = html.elem("div")[hi]` and `#assert(false, message: "reached")`. Drive `target/debug/rheo lsp` over stdio (initialize with `rootUri` = the temp dir, `initialized`, `textDocument/didOpen` of `a.typ`, wait ~10 s) and confirm the published diagnostics contain `reached` and not `unknown variable: html`. If tinymist rejects or ignores `--features` in `typstExtraArgs` (the server logs it on stderr, or `unknown variable: html` persists), **fallback:** drop step 1's arg and instead set the environment variable `TYPST_FEATURES=html,bundle` on the spawned tinymist child (the spawn is `Command::new(tinymist.program())`: `rg -n 'Command::new\(tinymist.program\(\)\)' crates`, one hit, proxy.rs ~line 873), then repeat this check. Say in your report which mechanism worked.
3. Update the tests that assert the exact `typstExtraArgs` array, all in proxy.rs's tests: `initialize_adds_version_input`, `initialize_keeps_editor_options_and_extends_extra_args`, `add_inputs_appends_sorted_pairs_and_keeps_prior_args` (`rg -n 'fn initialize_adds_version_input|fn initialize_keeps_editor_options_and_extends_extra_args|fn add_inputs_appends_sorted_pairs_and_keeps_prior_args' crates`) — only where the new arg actually appears in what they assert. Add one test that an editor-supplied `--features` is replaced, not duplicated (skip if you used the env-var fallback; then add a test that the child command carries the env var if the spawn is testable, else say so).
4. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- Do not change rheo's own world features in crates/core.
- Do not touch diagnostics placement (crates/cli/src/lsp/diagnostics.rs) — sibling birds under label `fix-lsp-package-diagnostics` handle that.
- Do not add `--features` handling to `rheo compile`/`watch`.

## VERIFY

```
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

Pass, plus the step-2 stdio check publishes `reached` and no `unknown variable: html`.

## Human follow-up (not for the worker)

After `cargo install --path crates/cli`, opening waterline's `rookery/nest/today.typ` should no longer show `unknown variable: html` on `_lib/template.typ`.