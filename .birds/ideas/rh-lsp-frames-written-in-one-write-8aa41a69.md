---
id: rh-lsp-frames-written-in-one-write-8aa41a69
short-id: 8a
title: LSP frames written in one write
created-at: 2026-12-24T19:50:40+01:00
priority: 2
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T16:00:46+01:00
---
`Framing::write_raw` in `crates/cli/src/lsp/framing.rs` (`rg -n 'fn write_raw' crates/cli/src/lsp`) writes an LSP frame as `write!(writer, "Content-Length: {}\r\n\r\n", …)` followed by `write_all(body)`. On an unbuffered `ChildStdin` that is several syscalls per frame. If the writer dies between them (for example the router is SIGKILLed by its own parent while forwarding to a project child), the child reads `Content-Length: ` and then EOF. `read_header_line` returns the partial line, `""` fails to parse, and the child prints `Error: IO error while proxying LSP traffic: invalid Content-Length header` (`proxy.rs`), which reads like a protocol bug although the peer just died.

Seen from bower's test suite (bower bird cd9), not reproduced in 39 later runs against rheo 0.7.0.

Touches: crates/cli/src/lsp/framing.rs

## Steps

1. In `write_raw`, build the whole frame (header plus body) in one `Vec<u8>` and send it with a single `write_all`, then `flush`.
2. In `read_header_line` (same file), treat a header line cut off by EOF (no `\r\n`) as `io::ErrorKind::UnexpectedEof`, so a dead peer reads as EOF, not "invalid Content-Length header".
   The `Content-Length` parse failure is mapped to `InvalidData` near the top of `framing.rs`; the EOF check must return before that parse is reached.
3. Unit test: reading `b"Content-Length: "` gives `UnexpectedEof`.

## VERIFY

1. `cargo test -p rheo-cli framing` (or the crate's own test command) passes with the new test.