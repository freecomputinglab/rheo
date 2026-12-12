---
id: rh-release-on-github-actions-af09339e
short-id: af0
title: release on GitHub Actions
created-at: 2026-12-12T10:24:57+01:00
priority: 10
labels:
- release-github-actions
deps: []
closed: true
closed-at: 2026-12-12T10:35:57+01:00
---
# Release builds run on GitHub Actions, from a tag mirrored off Tangled

## Problem

The release workflows on Tangled's hosted spindle (`.tangled/workflows/release-{linux,windows}-{x86_64,aarch64}.yml`,
`publish-crates.yml`) keep timing out at the spindle's 15-minute limit: a fat-LTO release link of `rheo` is ~6 minutes
and clone + cache restore + NixOS activation ~3. The spindle also has no macOS builder, so the Apple targets are not
built at all. Up to 0.6.4 GitHub Actions built all six targets on native runners.

Operator decision 2026-12-12: **regular CI (`ci.yml`, `packages-*.yml`, `mirror.yml`) stays on Tangled. Only the
release moves to GitHub Actions, and it runs only when a `vX.Y.Z` tag on `main` is pushed to Tangled and mirrored to
GitHub.** No branch dry runs, no manual-run build mode.

## The shape

The tag is pushed to Tangled by hand (`git push tangled vX.Y.Z`). `mirror.yml` copies it to
`github.com/freecomputinglab/rheo`, whose tag push starts `.github/workflows/release.yml`. `.github/` lives in the
Tangled repo like any other file and reaches GitHub through the mirror.

### `.tangled/workflows/mirror.yml`

Add a trigger so a pushed tag is mirrored at once, not at the next merge:

```yaml
when:
  - event: [push]
    branch: [main]
  - event: [push]
    tag: ["v*"]
  - event: [manual]
```

The push itself already sends `refs/tags/*`; nothing else changes. Update the header comment ("after every merge" →
"after every merge and every pushed `v*` tag").

### `.github/workflows/release.yml` (new)

`on: push: tags: ["v*"]` only. Jobs:

1. **`mode`** (ubuntu-latest): `actions/checkout@v4` with `fetch-depth: 0`. Fail unless the tagged commit is on main:
   `git merge-base --is-ancestor "$GITHUB_SHA" origin/main` (GitHub's main is Tangled's main plus one banner commit, so
   a Tangled main commit is an ancestor). Then `.github/scripts/release-mode.sh` prints `publish` or `skip`; expose it
   as a job output. Needs the R2 secrets (it HEADs the zips).
2. **`build`** (needs mode, `if: needs.mode.outputs.mode == 'publish'`), matrix, `fail-fast: false`:

   | target | runner | how |
   |---|---|---|
   | x86_64-unknown-linux-gnu | ubuntu-latest | cargo-zigbuild, `--target x86_64-unknown-linux-gnu.2.31` |
   | aarch64-unknown-linux-gnu | ubuntu-24.04-arm | cargo-zigbuild, `--target aarch64-unknown-linux-gnu.2.31` |
   | x86_64-apple-darwin | macos-latest | `cargo build` |
   | aarch64-apple-darwin | macos-latest | `cargo build` |
   | x86_64-pc-windows-msvc | windows-latest | `cargo build` |
   | aarch64-pc-windows-msvc | windows-11-arm | `cargo build` |

   - The toolchain comes from `rust-toolchain.toml` (rustup on the runners honours it); `rustup target add <target>`.
   - `Swatinem/rust-cache@v2` keyed on the target.
   - Linux keeps today's flags exactly (read `release-linux-x86_64.yml` before deleting it):
     `cargo zigbuild --locked --release -p rheo -p rheo-core --features typst-kit/vendor-openssl --target <t>.2.31`,
     then the `file` loader check (`/lib64/ld-linux-x86-64.so.2` for x86_64, `/lib/ld-linux-aarch64.so.1` for
     aarch64). Install zig with `mlugg/setup-zig@v2` and cargo-zigbuild with `taiki-e/install-action@v2`
     (`tool: cargo-zigbuild`).
   - macOS/Windows: `cargo build --locked --release --bin rheo --target <t>`. No cargo-xwin, no clang-cl wrapper:
     native MSVC handles psm's assembly.
   - Zip to `rheo-<target>.zip` holding only the binary (`rheo` or `rheo.exe`) at the archive root: `zip -9` on
     Linux/macOS, `Compress-Archive` (pwsh) on Windows. `actions/upload-artifact@v4`, name = target.
3. **`publish-zips`** (needs build; ubuntu-latest): `actions/download-artifact@v4` (merge-multiple), then
   `.github/scripts/publish-zips.sh dist/rheo-*.zip`. awscli is preinstalled on ubuntu runners.
4. **`publish-crates`** (needs build; ubuntu-latest): the loop from `publish-crates.yml`'s Publish step, unchanged
   (skip a crate already on crates.io), with `CARGO_REGISTRY_TOKEN: ${{ secrets.CRATES_IO_TOKEN }}`. Its decision is
   crates.io's, not the zip mode: gate it on `release-mode.sh crates` in its own first step. Needs `pkg-config` and
   `libssl-dev` (preinstalled on ubuntu-latest).

Secrets (GitHub repo secrets, the operator adds them): `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY`, `R2_ENDPOINT`,
`CRATES_IO_TOKEN`. Put them in `env:` only on the jobs that need them.

### Scripts

`git mv` `.tangled/scripts/release-mode.sh` and `publish-zips.sh` to `.github/scripts/`. In `release-mode.sh`:

- Modes become `publish` and `skip` only (drop `build`; there is no manual run).
- Read `GITHUB_EVENT_NAME` (`push`), `GITHUB_REF_TYPE` (`tag`), `GITHUB_REF_NAME` instead of `TANGLED_PIPELINE_KIND`,
  `TANGLED_REF_TYPE`, `TANGLED_REF_NAME`. Keep the tag-vs-Cargo.toml mismatch failure.
- `zips` takes the six targets; `crates` unchanged.
- Update the header comment ("a spindle cannot filter on labels" no longer applies — say the version in Cargo.toml
  decides, and a tag already published skips).

### Delete

`.tangled/workflows/release-linux-x86_64.yml`, `release-linux-aarch64.yml`, `release-windows-x86_64.yml`,
`release-windows-aarch64.yml`, `publish-crates.yml`, and `.tangled/scripts/xwin-aarch64/`.

### Docs

- `docs/new-releases.md`: rewrite to the new flow. Steps: PR bumps version + changelog (only Tangled `ci` runs);
  merge; push the annotated tag to Tangled; the mirror copies it to GitHub; watch the **Release** workflow on
  GitHub's Actions tab; to retry, "Re-run failed jobs" there (publishing is idempotent). Drop the dry-run step, the
  15-minute explanation and "Apple targets are not built yet". Keep "After the release" and add the two Apple
  zips' URLs as checks. Mention the operator one-offs: the four GitHub secrets, and that `GITHUB_MIRROR_TOKEN` needs
  **Workflows: write** or GitHub refuses a mirror push that touches `.github/workflows/`.
- `CLAUDE.md` "## Release": replace Spindle/`.tangled/workflows/release-*.yml`/`.tangled/scripts/release-mode.sh`
  with the GitHub flow in the same 4 steps, briefly. Step 1 no longer says the PR runs a release check.
- `rg -n 'release-mode|publish-zips|release-(linux|windows)|publish-crates|xwin' --hidden -g '!target' -g '!.jj' -g '!.birds'`
  returns nothing stale afterwards.

## Out of scope

Bundling tinymist (bird 28); code signing / notarisation; the birds 6f, 1f, 863 (the operator retires/rewrites them).

## VERIFY

- `actionlint .github/workflows/release.yml` is clean if actionlint is available (`nix run nixpkgs#actionlint --`);
  otherwise the YAML parses (`python3 -c 'import yaml,sys; yaml.safe_load(open(sys.argv[1]))' <file>`).
- `bash -n` on both scripts; `shellcheck` clean if available (`nix run nixpkgs#shellcheck --`).
- `release-mode.sh` by hand: `GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=branch release-mode.sh zips x` prints `skip`;
  `GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=tag GITHUB_REF_NAME=v0.0.1 release-mode.sh crates` exits non-zero (tag ≠
  Cargo.toml); `GITHUB_EVENT_NAME=workflow_dispatch … ` prints `skip`; with the real version as the tag,
  `release-mode.sh crates` prints `skip` if crates.io already has it, else `publish`.
- The real proof is the operator's: push the next tag and watch all six builds and both publish jobs go green.