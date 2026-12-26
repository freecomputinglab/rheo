---
id: rh-a-peer-dying-mid-frame-ends-the-proxy-1d559954
short-id: 1d
title: A peer dying mid-frame ends the proxy quietly
created-at: 2026-12-26T16:01:19+01:00
priority: 1
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T16:07:07+01:00
---
## Problem

`Framing::read_frame` (`crates/cli/src/lsp/framing.rs`) now returns `io::ErrorKind::UnexpectedEof` when the peer's stream ends part-way through a frame header, instead of "invalid Content-Length header". But the single-project proxy still treats that as a failure: its editor pump (`crates/cli/src/lsp/proxy.rs`, `rg -n 'while let Some\(frame\) = Framing::read_frame\(&mut editor_in\)\?' crates/cli/src/lsp/proxy.rs`, one hit) propagates it with `?`, and the child exits printing `Error: IO error while proxying LSP traffic: ...` when its router was killed mid-write. The router (`crates/cli/src/lsp/router.rs`, `fn run`) already handles this: any read error logs `warn!(%err, "could not read from the editor")` and is treated as the editor going away.

## Steps

1. In the proxy's editor pump, treat an `UnexpectedEof` error from `read_frame` exactly like `Ok(None)` (the editor closed its input): log one `debug!` line that the editor's stream ended mid-frame, and leave the loop normally. Any other error kind still propagates.
2. Check the other `read_frame` loop in `proxy.rs` that reads tinymist's stdout (`rg -n 'Framing::read_frame\(&mut stdout\)\?' crates/cli/src/lsp/proxy.rs`): apply the same rule there if a dying tinymist mid-frame currently surfaces as a proxy error.
3. Unit test: feed the pump (or the smallest function that wraps the loop) a reader holding `b"Content-Length: "` and assert it returns `Ok`, not `Err`.

## Verify

`cargo test -p rheo lsp` passes; `cargo clippy -p rheo --all-targets -- -D warnings` clean. (The crate is `rheo`, not `rheo-cli`.)

Touches: crates/cli/src/lsp/proxy.rs