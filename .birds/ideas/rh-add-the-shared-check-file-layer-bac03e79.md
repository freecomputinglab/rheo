---
id: rh-add-the-shared-check-file-layer-bac03e79
short-id: ba
title: Add the shared check-file layer
created-at: 2026-12-10T10:27:29+01:00
priority: 3
labels:
- feat-watch-lsp-handoff
deps: []
closed: true
closed-at: 2026-12-10T10:28:51+01:00
---
## Problem

`rheo watch` (the dev server) and `rheo lsp` (the editor's language server) each compile the whole project independently. On waterline's rookery that is about 46 s cold each, competing for the same CPU when both run. A follow-up change will let a running watch hand its results to the language server through files in the build directory. This bird adds only the **shared file layer** both sides will use. No behaviour changes.

## Decision (already made)

Add a new core module `crates/core/src/check_files.rs`, declared in `crates/core/src/lib.rs` next to `pub mod label_cache;`, with:

1. **`pub fn check_dir(project: &ProjectConfig) -> Option<PathBuf>`**: the `.rheo-check` directory under the project's build dir. Compute it exactly as `CacheKey::for_project` in `crates/core/src/label_cache.rs` does today: `crate::build::resolve_build_dir(project, None).ok()?`, then `OutputConfig::new(&project.root, build_dir).dir_for_plugin(".rheo-check")`. It deliberately ignores any CLI `--build-dir`, so both processes agree. Change `CacheKey::for_project` to call `check_dir`, removing its duplicate computation.
2. **`pub fn write_json_atomic(path: &Path, value: &impl Serialize) -> std::io::Result<()>`**: `create_dir_all` the parent, write `<dir>/.<file name>.<pid>.tmp`, then rename over `path`. This is the same scheme as `CacheKey::write` (`rg -nF 'let tmp = dir.join(' crates/core/src/label_cache.rs`). Make `CacheKey::write` use it.
3. **The watch marker.** A `pub struct WatchMarker { pub pid: u32, pub rheo_version: String, pub root: PathBuf }` (serde Serialize and Deserialize), stored as `<check_dir>/watch.json`, with:
   - `pub fn write(dir: &Path) -> io::Result<()>`: writes the current process's marker atomically. The watch calls it repeatedly as a heartbeat.
   - `pub fn remove(dir: &Path)`: best-effort delete.
   - `pub fn is_live(dir: &Path) -> bool`: true iff `watch.json` exists, parses, has `rheo_version == env!("CARGO_PKG_VERSION")`, and its file **mtime is within the last 6 seconds**. The heartbeat interval is 2 s, so this allows three missed beats. Expose the two durations as `pub const HEARTBEAT: Duration = Duration::from_secs(2)` and `pub const STALE_AFTER: Duration = Duration::from_secs(6)`.
4. **The diagnostics file.** `pub fn write_diagnostics(dir: &Path, by_uri: &BTreeMap<String, Vec<serde_json::Value>>) -> io::Result<()>` and `pub fn read_diagnostics(dir: &Path) -> Option<BTreeMap<String, Vec<serde_json::Value>>>`, stored as `<check_dir>/diagnostics.json` and written atomically. The values are already-converted LSP `Diagnostic` objects keyed by `file://` URI. Conversion is the CLI's job (a later change), so core stays LSP-agnostic beyond JSON.

`serde` and `serde_json` are already core dependencies; `label_cache.rs` uses both. Check `crates/core/Cargo.toml`. No new crates. Use no pid-alive checks: liveness is the mtime heartbeat only.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'pub fn for_project(project: &ProjectConfig, buffers: &Buffers) -> Option<Self>' crates`: `CacheKey::for_project` in `crates/core/src/label_cache.rs` (~77). Its first two lines compute the dir; replace them with `check_dir`.
- `rg -nF 'pub fn write(&self' crates/core/src/label_cache.rs`: `CacheKey::write` (~135), with the temp-file and rename scheme to move into `write_json_atomic`.
- `rg -nF 'pub mod label_cache;' crates/core/src/lib.rs`: the module list.
- `rg -nF 'fn write_leaves_no_temp_file' crates`: the label_cache test to keep passing; it is the model for the new tests.

## Steps

1. Create `check_files.rs` with a module doc explaining the handoff: watch writes, the language server reads, and staleness falls back to the language server's own checks.
2. Implement items 1–4. Refactor `label_cache.rs` to use `check_dir` and `write_json_atomic`, without changing its behaviour or file name (`labels.json`).
3. Unit tests in `check_files.rs`:
   - `write_json_atomic` leaves no temp file;
   - marker `write` then `is_live` is true;
   - a marker whose mtime is set 10 s in the past is not live (set it with `std::fs::File::set_modified`, stable since Rust 1.75);
   - a marker with a different `rheo_version` is not live;
   - a missing marker is not live;
   - diagnostics round-trip through write and read;
   - `remove` deletes the marker.

## Non-goals

- Do not touch `crates/cli`. Nothing writes or reads these files yet.
- Do not add `notify`, `libc` or any new dependency.
- Do not change the label cache's format or merge logic.

## Verify

- `cargo test -p rheo-core --lib check_files` passes.
- `cargo test -p rheo-core --lib label_cache` still passes.
- `just lint` and `just test` pass.

Touches: crates/core/src/check_files.rs, crates/core/src/lib.rs, crates/core/src/label_cache.rs