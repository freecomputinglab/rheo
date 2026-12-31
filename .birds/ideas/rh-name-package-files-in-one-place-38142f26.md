---
id: rh-name-package-files-in-one-place-38142f26
short-id: '38'
title: Name package files in one place
created-at: 2026-12-31T15:01:35+01:00
priority: 1
labels:
- fix-lsp-package-diagnostics
- austringer
deps: []
closed: true
closed-at: 2026-12-31T15:03:53+01:00
---
# Names a package file in one place

Goal: `crates/core/src/world.rs` builds the package-qualified name of a file (`@ns/name:ver/path`) in exactly one function, used by both sites that build it today, so they cannot drift apart. Pure refactor: every name produced stays byte-identical.

Touches: crates/core/src/world.rs

## The two sites (both in crates/core/src/world.rs)

1. In `fn synthesize(&self, id: FileId)`: `rg -n 'VirtualRoot::Package\(spec\) => format!\("\{spec\}\{\}", id.vpath\(\).get_with_slash\(\)\)' crates` — one hit, ~line 635. This is the key rheo looks a file up by and records it under in the source map.
2. In `fn name(&'a self, id: FileId)` (the codespan `Files` impl): `rg -n 'format!\("\{package\}\{\}", vpath.get_with_slash\(\)\)' crates` — one hit, ~line 755. This is the display name in diagnostics.

Both produce `format!("{spec}{}", vpath.get_with_slash())` for a `VirtualRoot::Package(spec)` id. If they ever differ, a diagnostic's file name stops matching the source-map name, and `rheo lsp`'s placement of package diagnostics (crates/cli/src/lsp/diagnostics.rs, names starting with `@`) silently breaks.

## Steps

1. Add a small free function (or associated fn) near `fn synthesize`, e.g. `fn package_qualified(spec: &PackageSpec, vpath: &VirtualPath) -> String`, returning `format!("{spec}{}", vpath.get_with_slash())`. Use the exact types those two sites already have in hand (check the imports at the top of world.rs; don't add new dependencies).
2. Replace both sites' `format!` with a call to it. Do not change anything else in either function.
3. `cargo fmt && cargo clippy -- -D warnings`.

## Non-goals

- No behaviour change; no new test needed beyond the existing ones (`package_file_keeps_its_package_name` in world.rs's tests — `rg -n 'fn package_file_keeps_its_package_name' crates` — already pins site 1's output).
- Do not touch any other file.

## VERIFY

```
cargo test --lib -p rheo-core
cargo test --lib -p rheo
cargo fmt --check && cargo clippy -- -D warnings
```

All pass, and `rg -n 'format!\("\{(spec|package)\}\{\}"' crates/core/src/world.rs` shows exactly one hit, inside the new helper.