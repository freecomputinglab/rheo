---
id: rh-release-windows-green-on-the-release-6f70bfa2
short-id: 6f
title: release-windows green on the release branch
created-at: 2026-12-11T16:11:03+01:00
priority: 10
labels:
- fix-release-windows-aarch64
deps: []
closed: false
---
# release-windows goes green for both targets on the release branch

Touches: .tangled/workflows/release-windows.yml, .tangled/scripts/xwin-aarch64/clang-cl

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

## Status of CI (2026-12-11, end of session)

The last failing release-windows log (the error above) is the **unfixed** behaviour: the wrapper never ran. The
release-linux log from the same round compiled `rheo-core v0.6.4`, which only `main` has, so the operator's manual
runs almost certainly ran on `main`, not on `release/0-7-0`. release-windows has no PR trigger
(`when:` is a `v*` tag push or manual), so it must be started by hand **on the `release/0-7-0` ref**.

## Steps

1. Operator: run release-windows by hand on `release/0-7-0`. In the log confirm the aarch64 step shows
   `export PATH="$PWD/.tangled/scripts/xwin-aarch64:$PATH"` and cargo says `Compiling rheo-core v0.7.0`. The cache key
   hashes the workflow file, so the first run is cold and may hit the 15-minute limit; re-run (cache is saved
   `when: always`). If green, this bird is done: alight it empty with a note.
2. If the spindle UI cannot run a manual workflow on a non-`main` ref: merge the release PR first and let the
   `v0.7.0` tag push run it (see 863 step 5), re-running until green.
3. If it still fails **on the right commit**, add a temporary diagnostic line before `cargo xwin build` in the
   aarch64 step: `command -v -a clang-cl; ls -l .tangled/scripts/xwin-aarch64/` and re-run. Suspects, in order:
   the checkout lost the executable bit (then `chmod +x` it in the step), the unwrapped `clang-cl` missing from
   the microvm's PATH (then the wrapper prints "no real clang-cl on PATH"), or cc-rs resolving `clang-cl` to an
   absolute path. Remove the diagnostic once green.

## VERIFY

release-windows on the release ref (or the `v0.7.0` tag) is green: both `Build` steps finish, the Zip step
makes `rheo-x86_64-pc-windows-msvc.zip` and `rheo-aarch64-pc-windows-msvc.zip`, and in `publish` mode both are
at `https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo/v0.7.0/`.