---
id: rh-fold-rheo-packages-into-rheo-as-packages-527302fa
short-id: '52'
title: Fold rheo-packages into rheo as packages/
created-at: 2026-12-10T14:34:13+01:00
priority: 2
labels:
- fold-rheo-packages
deps: []
closed: true
closed-at: 2026-12-10T14:47:43+01:00
---
> **Orchestrator, before slipping:** parked until the operator chooses to fold rheo-packages (decided
> 2026-12-10: "eventually"). Check `/home/lox/code/_tangled/rheo-packages` has no unpushed work first
> (`jj log -r 'main@tangled..main'` there prints nothing). Unpark with `bd idea unpark <id>`.

Touches: packages/, .tangled/workflows/packages-check.yml, .tangled/workflows/packages-publish.yml, README.md, CLAUDE.md

Repo: `/home/lox/code/_tangled/rheo` (work in the flight). The source is the separate checkout
`/home/lox/code/_tangled/rheo-packages`, branch `main`. Read from it, and never edit it.

## Goal

The `@rheo` Typst packages move into the rheo monorepo as **`packages/`**, the fourth fold after `tests/`,
`site/` and `skills/rheo-author/`. It is a **snapshot copy** of rheo-packages' `main` with no history. The
packages keep their `<name>/<version>/` layout, now under `packages/`, and keep publishing to the **same**
release keys, `tangled/fcl.ohrg.org/rheo-packages/<name>-<version>/<name>-<version>.tar.gz`, which rheo's
built-in registry (`REGISTRY_URL` in `crates/core/src/packages/mod.rs`) reads. That key prefix is a URL every
installed rheo knows; it does **not** change.

## Decisions already made (do not re-derive)

- **Copy the files rheo-packages tracks on `main`**, not its working copy: built `dist/`, `node_modules/` and
  other untracked files must not come along. Leave out `.birds/` (it has no open birds), `.github/` (GitHub
  Actions are off and the workflows are replaced) and `.tangled/` (ported in step 3).
- **`packages/` keeps its own `flake.nix`, `flake.lock` and `.envrc`.** Its devShell (node, pnpm, just, typst)
  differs from rheo's Rust one, and direnv picks the nearest `.envrc`, so `packages/` gets its own shell.
- **Workflows move into rheo's `.tangled/workflows/`**, renamed `packages-check.yml` and `packages-publish.yml`,
  and run **only when `packages/` changes**: every `push`/`pull_request` condition gets `paths: ["packages/**"]`
  (Tangled spindle conditions take a `paths` glob list; a condition matches when a changed file matches). The
  `manual` trigger stays. Every step runs from `packages/` (prefix `cd packages && `), so the relative globs
  (`*/*/typst.toml`, `find . -name typst.toml`) and the namespace symlink (`ln -s "$PWD" ...`) keep working.
- **Secrets:** `packages-publish.yml` needs `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `R2_ENDPOINT` on the
  **rheo** repo (today they are on rheo-packages). That is a human follow-up, below.

## Steps

1. **Copy.** From the flight root, write the list of files to copy and rsync exactly those:
   ```sh
   mkdir -p packages
   jj -R /home/lox/code/_tangled/rheo-packages --ignore-working-copy file list -r main \
     | rg -v '^\.(birds|github|tangled)/' > /tmp/claude-1000/packages-files.txt
   rsync -a --files-from=/tmp/claude-1000/packages-files.txt /home/lox/code/_tangled/rheo-packages/ packages/
   ```
   `rsync` copies from the source's working copy, so first confirm it matches `main`:
   `jj -R /home/lox/code/_tangled/rheo-packages status` must say "The working copy has no changes" with `main` as
   the parent. If not, stop and report. (If `rsync` is missing: `nix shell nixpkgs#rsync -c rsync …`.)
2. **Check nothing was silently ignored.** rheo's root ignore file once dropped a whole fixture from a fold. Compare:
   `diff <(sort /tmp/claude-1000/packages-files.txt) <(jj file list packages | sed 's|^packages/||' | sort)`
   must print nothing. If it lists files, find the root ignore rule that hides them and narrow it so it no longer
   matches anything under `packages/`; never delete a file to make the diff pass.
3. **Port the workflows.** Copy `/home/lox/code/_tangled/rheo-packages/.tangled/workflows/check.yml` to
   `.tangled/workflows/packages-check.yml` and `publish-packages.yml` to `.tangled/workflows/packages-publish.yml`,
   then in each:
   - add `paths: ["packages/**"]` to every `push` and `pull_request` condition under `when:`;
   - prefix every step's command with `cd packages && ` (for a `command: |` block, add `cd packages` as its first line);
   - add a comment at the top: these build and publish the `@rheo` packages in `packages/`, and run only when it changes.
   Change nothing else in them.
4. **Docs inside `packages/`.** In `packages/CLAUDE.md` and `packages/readme.md`, find the repo's clone URL and
   setup (`rg -n -i 'tangled.org|github.com|clone|ln -s' packages/CLAUDE.md packages/readme.md`). Say the packages
   live in `packages/` of `https://tangled.org/fcl.ohrg.org/rheo`, and make paths and the namespace symlink
   command point at `<rheo checkout>/packages`. Leave everything else as it is.
5. **rheo's `README.md` and `CLAUDE.md`.** Next to the `skills/rheo-author/` line each already has, add one line:
   `packages/` holds the `@rheo` Typst packages, published to releases.ohrg.org when they change.

## Not this bird

- Do not edit `/home/lox/code/_tangled/rheo-packages`, and do not archive or delete any repo.
- Do not change `REGISTRY_URL`, the release key prefix, any package's version or content, or `crates/`.
- Do not touch `tests/`, `site/`, `skills/` or rheo's own `ci.yml`/`compat.yml`/`mirror.yml`.

## Verify

From the flight root:

1. Step 2's `diff` prints nothing.
2. `(cd packages && nix develop path:. --command just check-versions)` passes.
3. `nix run nixpkgs#yq-go -- e '.when[0].paths[0]' .tangled/workflows/packages-check.yml .tangled/workflows/packages-publish.yml`
   prints `packages/**` twice.
4. `rg -c 'cd packages' .tangled/workflows/packages-check.yml` equals the number of steps
   (`nix run nixpkgs#yq-go -- e '.steps | length' .tangled/workflows/packages-check.yml`).
5. `ls packages/.birds packages/.github packages/.tangled` fails for all three.

## Human follow-up after landing (not for the worker)

1. Add `AWS_ACCESS_KEY_ID`, `AWS_SECRET_ACCESS_KEY` and `R2_ENDPOINT` to rheo's Settings → Pipelines → Secrets
   (the same values rheo-packages has).
2. Push rheo; then run `packages-publish` by hand once: every package is already in the bucket, so it should
   skip all 19 and go green. Run `packages-check` by hand too.
3. Point the dev symlink at the monorepo, if this machine uses one (`packages/CLAUDE.md` says how).
4. Then archive rheo-packages on GitHub by hand (tracker bird "GitHub: label mirrors and archive merged repos by hand"). Decide separately whether to delete the
   Tangled `fcl.ohrg.org/rheo-packages` repo: anything that names it in a `[packages.<ns>] repo = ...` table
   (for example rheo's own docs and tests) would need repointing first.