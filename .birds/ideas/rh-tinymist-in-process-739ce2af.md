---
id: rh-tinymist-in-process-739ce2af
short-id: '73'
title: bundled tinymist
created-at: 2026-12-10T20:32:08+01:00
priority: 3
labels:
- feat-lsp-bundled-tinymist
deps:
- blocked-by:rh-in-process-tinymist-spike-8dc884a2
closed: true
closed-at: 2026-12-26T15:58:09+01:00
---
# `rheo lsp` runs a tinymist bundled inside the `rheo` binary (feature `bundled-tinymist`)

Touches: crates/cli/Cargo.toml, crates/cli/build.rs, crates/cli/src/lsp/proxy.rs, crates/cli/src/lsp/tinymist.rs, crates/cli/src/lsp/mod.rs

`rheo lsp` starts `tinymist lsp` as a subprocess found on PATH, and fails with "`tinymist` was not found on
PATH; `rheo lsp` proxies it" when there is none. rheo should be one standalone binary: editors, and other
tools that spawn `rheo lsp` (bower's language server among them), should need only `rheo` installed.

## Operator decisions (2026-12-11)

- Linking tinymist as a library is ruled out: the spike (`docs/lsp/spikes/in-process-tinymist.md`) found it
  builds only against tinymist's Typst fork, which would swap rheo's own Typst and make rheo unpublishable on
  crates.io. Instead rheo **embeds a prebuilt tinymist binary** with `include_bytes!` and runs it as today's
  subprocess. This bird was "tinymist in-process"; the old in-process plan is gone.
- Behind a cargo feature, `bundled-tinymist`, **off by default**: crates.io caps a crate at 10 MB and tinymist
  is ~78 MB, so `cargo publish`/`cargo install` builds stay as they are (tinymist from PATH). The release
  workflows turn it on (separate bird "release zips bundle tinymist").
- Why embedded and not shipped beside `rheo` in the zip: `cargo binstall` installs only the binaries the crate
  declares, so a second file in the zip would be dropped.
- Resolution order when `rheo lsp` needs tinymist: `RHEO_TINYMIST` (a path, for debugging another tinymist),
  then the bundled copy (feature on), then `tinymist` on PATH. Bundled beats PATH because an editor often puts
  its own, possibly incompatible, tinymist on PATH, and the bundled one is the version tested with this rheo.

## Facts (verified 2026-12-11)

- Spawn site: `rg -nF 'Command::new("tinymist")' crates/cli/src/lsp/proxy.rs` (one hit, in
  `TinymistChild::spawn`, ~line 871; a second hit near line 1084 is the test helper `tinymist_on_path`). It pipes stdin/stdout/stderr and maps `NotFound` to the PATH error.
  Nothing else in the proxy needs to change: the spike confirms only the program path moves.
- Upstream releases: `https://github.com/Myriad-Dreamin/tinymist/releases/download/v<ver>/` has
  `tinymist-<target>.tar.gz` for linux/mac targets, `tinymist-<target>.zip` for windows, and a `sha256.sum`.
  Latest at filing: v0.15.14 (for Typst 0.15). Every rheo release target has an asset
  (`x86_64-unknown-linux-gnu`, `aarch64-unknown-linux-gnu`, `x86_64-pc-windows-msvc`,
  `aarch64-pc-windows-msvc`; the apple ones exist too).
- `flate2` is already in the dependency graph (`rg -n '^name = "flate2"' Cargo.lock`); use it to compress the
  embedded bytes rather than adding a compression crate. Check before assuming.
- No build script exists in `crates/cli` today (`ls crates/cli/build.rs` fails): this bird adds one.

## Steps

1. `crates/cli/Cargo.toml`: add feature `bundled-tinymist = []` (plus `flate2` as a build-dependency and,
   if needed, a normal dependency gated on the feature).
2. `crates/cli/build.rs`: when `CARGO_FEATURE_BUNDLED_TINYMIST` is set, read the tinymist executable at the
   path in env `RHEO_BUNDLED_TINYMIST` (panic with a clear message if unset or missing; emit
   `cargo:rerun-if-env-changed` and `cargo:rerun-if-changed` for it), gzip it into `OUT_DIR/tinymist.gz`, and
   export its version (`RHEO_BUNDLED_TINYMIST_VERSION`, panic if unset) to the crate via `cargo:rustc-env`.
   **The build script does no network access**; the workflow downloads and verifies the binary.
3. New module `crates/cli/src/lsp/tinymist.rs` with a small type (e.g. `TinymistBinary`) that resolves the
   program per the order above. The bundled branch (cfg feature) decompresses
   `include_bytes!(concat!(env!("OUT_DIR"), "/tinymist.gz"))` once into
   `<cache dir>/rheo/tinymist/<version>-<short hash of the bytes>/tinymist[.exe]` (use the platform cache dir
   rheo already uses for packages if there is one: `rg -n 'cache_dir|dirs::' crates`), writing to a temp file
   in the same directory and renaming into place so concurrent `rheo lsp` children cannot see a half-written
   file; set the executable bit on unix. Reuse an existing extraction.
4. `TinymistChild::spawn` uses the resolved path. The `NotFound` error names what was tried
   (`RHEO_TINYMIST`, bundled, PATH).
5. Tests: unit-test the resolution order (env var wins; without the feature, PATH is used) and the extraction
   (idempotent, atomic rename). Existing LSP tests keep their `tinymist_on_path()` skips for the
   feature-off build.

## Not this bird

- Release workflows, nix packaging: bird "release zips bundle tinymist".
- User-facing text (CLI help, editors/nvim README, rheo-author skill, site, changelog): bird
  "docs: rheo lsp needs no tinymist".

## VERIFY

1. `cargo build` (feature off) behaves exactly as today; `cargo clippy --all-targets -- -D warnings` and
   `cargo test` pass.
2. Download one tinymist (`x86_64-unknown-linux-gnu`, v0.15.14) to a scratch dir, then
   `RHEO_BUNDLED_TINYMIST=<path> RHEO_BUNDLED_TINYMIST_VERSION=0.15.14 cargo build --features rheo/bundled-tinymist`,
   and with `tinymist` removed from PATH, the LSP tests in `crates/cli/tests/lsp_session.rs` pass
   (run them with the feature).
