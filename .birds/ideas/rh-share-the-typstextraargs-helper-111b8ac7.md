---
id: rh-share-the-typstextraargs-helper-111b8ac7
short-id: '111'
title: Share the typstExtraArgs helper
created-at: 2026-12-31T15:01:22+01:00
priority: 1
labels:
- fix-lsp-package-diagnostics
- austringer
deps: []
closed: true
closed-at: 2026-12-31T15:03:25+01:00
---
# Shares one helper for reaching tinymist's typstExtraArgs

Goal: the four functions in `crates/cli/src/lsp/proxy.rs` that append to the `initialize` request's `params.initializationOptions.typstExtraArgs` reach that array through one shared helper, instead of each repeating the same ~12 lines. Pure refactor: the JSON each produces must not change.

Touches: crates/cli/src/lsp/proxy.rs

## The four sites (all in crates/cli/src/lsp/proxy.rs)

Each repeats: get `params` as an object (else return) → `params.entry("initializationOptions").or_insert(Value::Null)` → replace a non-object with `json!({})` → `as_object_mut` → `match options.get_mut("typstExtraArgs") { Some(Value::Array(theirs)) => …, _ => options.insert("typstExtraArgs".into(), …) }`.

- `fn add_package_path(message: &mut Value, dir: &Path)` — `rg -n 'fn add_package_path\(' crates` (one hit, ~line 796). Removes an existing `--package-path X` pair, then appends ours.
- `fn add_features(message: &mut Value)` — `rg -n 'fn add_features\(' crates` (one hit, ~line 824). Removes an existing `--features X` / `--features=X`, then appends `--features html,bundle`.
- `fn add_inputs(message: &mut Value, inputs: &HashMap<String, String>)` — `rg -n 'fn add_inputs\(' crates` (one hit, ~line 853). Appends sorted `--input k=v` pairs.
- `fn rewrite_initialize(request: &mut Value)` — `rg -n 'fn rewrite_initialize\(' crates` (one hit, ~line 1062). Appends `--input rheo-version=<ver>`.

## Steps

1. Before editing, run `direnv exec /home/lox/code/_tangled/fcl.ohrg.org/rheo cargo test --lib -p rheo` (adjust the direnv path to wherever your orchestrator tells you the devShell lives) and note that these tests pass: `initialize_adds_version_input`, `initialize_keeps_editor_options_and_extends_extra_args`, `add_inputs_appends_sorted_pairs_and_keeps_prior_args`, `add_features_replaces_editor_features` (`rg -n 'fn add_features_replaces_editor_features' crates`). They pin the current output; they must pass unchanged afterwards — do not edit their expectations.
2. Add one private associated fn beside them, e.g. `fn extra_args_mut(message: &mut Value) -> Option<&mut Vec<Value>>`, that does the shared steps and returns the `typstExtraArgs` array, inserting an empty array when the key is missing **or holds a non-array** (today's `_ =>` arm replaces a non-array value, so this keeps that behaviour). Return `None` exactly where the current code returns early (no `params` object).
3. Rewrite the four functions to call it and then do only their own removal/append on the returned `Vec`. Keep each function's doc comment.
4. Add one test that a `typstExtraArgs` holding a non-array (e.g. `"typstExtraArgs": "oops"`) comes out as an array containing only ours, for `add_package_path` — if this fails before step 3 too, the old behaviour differed; then match the old behaviour and say so.
5. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- No change to which args are added, their order, or the replace-vs-duplicate rules.
- Do not touch any other function in proxy.rs or any other file.

## VERIFY

```
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

All pass; the four named tests pass without their expectations edited; `rg -c '"typstExtraArgs"' crates/cli/src/lsp/proxy.rs` outside the tests module drops to the helper's own uses.