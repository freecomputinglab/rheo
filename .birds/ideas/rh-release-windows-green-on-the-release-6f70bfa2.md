---
id: rh-release-windows-green-on-the-release-6f70bfa2
short-id: 6f
title: release-windows green on the release branch
created-at: 2026-12-11T16:11:03+01:00
priority: 10
labels:
- fix-release-windows-aarch64
deps: []
closed: true
closed-at: 2026-12-12T10:26:06+01:00
---
# release-windows goes green for both targets on the release branch

Touches: .tangled/workflows/release-{linux,windows}-{x86_64,aarch64}.yml, .tangled/scripts/xwin-aarch64/clang-cl

Blocks the 0.7.0 release (bird "Cut over: release rheo 0.7.0 from Tangled", 863). The operator runs CI; an agent
can reproduce and fix locally, then hand back a commit for the operator to push and run.

## The problem

`cargo xwin build --target aarch64-pc-windows-msvc` fails in `psm` (pulled in by stacker, via Typst):

```
cargo:warning=src/arch/aarch_aapcs64.s:30:1: error: unrecognized instruction mnemonic
cargo:warning=GLOBL(rust_psm_stack_direction)
...
error occurred in cc-rs: ... "clang-cl" "-nologo" "-MD" "-O2" "-Brepro" "--target=aarch64-pc-windows-msvc" ... "-c" "--" "src/arch/aarch_aapcs64.s"
```

psm 0.1.31/0.1.32: on a non-Windows host with an msvc-like compiler it picks the GNU `.s` file but skips the
`-xassembler-with-cpp` it needs, so the `GLOBL(...)`/`FUNCTION(...)` macros reach the assembler unexpanded.
x86_64-pc-windows-msvc is not affected (it uses a `.asm` path).

## What is already done (commit "Builds the aarch64 Windows release by preprocessing psm's assembly under clang-cl", e61f04db, bookmark `release/0-7-0`, pushed to Tangled 2026-12-11)

- `.tangled/scripts/xwin-aarch64/clang-cl` (executable): a wrapper that sends any `*.s` input through
  `clang --target=<t> -x assembler-with-cpp -DCFG_TARGET_OS_windows -DCFG_TARGET_ARCH_aarch64 -DCFG_TARGET_ENV_msvc`
  and execs the real `clang-cl` for everything else. It finds the real one by dropping its own directory from PATH.
- `release-windows.yml`: adds dependency
  `github:NixOS/nixpkgs/c555305170f8bdcc9d420912c04cdf3d6d61d08c#llvmPackages.clang-unwrapped` (nixpkgs' wrapped
  `clang` has no `clang-cl`; the unwrapped one does) and, in the aarch64 step only,
  `export PATH="$PWD/.tangled/scripts/xwin-aarch64:$PATH"`.
- Verified locally CI-style (rustup toolchain from `rust-toolchain.toml`, `XWIN_CACHE_DIR` scratch dir,
  `XWIN_VERSION=17 XWIN_SDK_VERSION=10.0.26100`, wrapper first on PATH, unwrapped clang on PATH): both targets
  build a `rheo.exe` (`file` says ARM64 / x86-64 PE32+). Debug builds; release differs only in Rust opt/LTO.
- Earlier dead ends (do not retry): a wrapper falling back to `clang --driver-mode=cl` makes cc-rs treat the
  compiler as non-MSVC and nix's cc-wrapper adds `-fPIC`, which the target rejects.

## Facts about cargo-xwin 0.23.1 (the pinned one; source read 2026-12-11)

- `setup_env_path` (src/compiler/common.rs) **appends** `XWIN_CACHE_DIR` to the end of PATH, so the wrapper put
  first on PATH wins over cargo-xwin's own `clang-cl`.
- `setup_clang_cl_symlink` (src/compiler/clang_cl.rs) always (re)creates `$XWIN_CACHE_DIR/clang-cl -> clang`.
  That symlink is at the end of PATH, so the wrapper's "real clang-cl" lookup would only land on it if no
  unwrapped `clang-cl` were installed.
- cargo-xwin sets `CC_<target>=clang-cl` (a bare name, resolved via PATH).

## Status of CI (2026-12-12)

- The run on `release/0-7-0` at e61f04db (pipeline `3n4hj43gend22`) proved the clang-cl wrapper works: psm compiled
  for aarch64. Both release workflows then timed out for a different reason. A warm build of one target is ~6
  minutes, nearly all the fat-LTO link of `rheo`, and clone + cache restore + NixOS activation is ~2m45s, so the
  second target in each workflow was killed mid-link at 15 minutes. Re-runs never converged: `rheo` itself is
  rebuilt every run, whatever the cache holds.
- Fix, commit 9a139b80 ("Builds each release target in its own workflow so one fat-LTO link fits the spindle's 15
  minutes"): release-linux.yml and release-windows.yml split into release-linux-x86_64.yml,
  release-linux-aarch64.yml, release-windows-x86_64.yml and release-windows-aarch64.yml, each with its own cache
  key. Only the windows-aarch64 one carries the clang-cl wrapper and `clang-unwrapped`.
- Considered and not done (not needed for the margin): thin LTO in CI (would ship a differently-built binary)
  and moving to the nixery engine (untested for cargo-zigbuild and the pinned cargo-xwin).
- Pipeline `3n4hkjvpcpx22` runs the four on 9a139b80. Their cache keys are new, so a first run may time out cold;
  re-run with `tg pipeline retry <id>` and the warm run should finish in ~9 minutes.

## Steps

1. Watch the four workflows: `tg pipeline view <id> --json`. Re-run any that time out on the cold cache.
2. When all four are green on a `release/0-7-0` commit (logs say `Compiling rheo-core v0.7.0`), alight this
   flight empty: the fix is already in the nest as 9a139b80.

## VERIFY

All four release workflows are green on the release ref: each `Build` step finishes and each Zip step makes its
`rheo-<target>.zip`. (Publishing them on the `v0.7.0` tag is 863's to check.)