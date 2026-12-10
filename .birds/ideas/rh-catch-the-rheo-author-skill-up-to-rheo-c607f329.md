---
id: rh-catch-the-rheo-author-skill-up-to-rheo-c607f329
short-id: c60
title: Catch the rheo-author skill up to rheo 0.6.4
created-at: 2026-12-10T13:06:28+01:00
priority: 3
labels:
- release-0-7-0
deps: []
closed: true
closed-at: 2026-12-10T19:10:45+01:00
---
Touches: skills/rheo-author/SKILL.md

Repo: rheo (this repo). The only file to edit is `skills/rheo-author/SKILL.md`. **Run every command below from
`skills/rheo-author/`**, so the anchors' bare `SKILL.md` resolves; paths like `changelog.md`,
`docs/contract.md` and `crates/...` are at the **repo root** (`../../` from there).

Part of the rheo **0.7.0** release (label `release-0-7-0`): the skill ships in step with the release that
first comes out of Tangled. The next bird, "Teach the rheo-author skill rheo 0.7.0", builds on this one.

## Goal

`skills/rheo-author/SKILL.md` teaches an agent rheo's author-facing surface. It was folded into this repo
from the old `rheo-author` repo's `main`, which is written against rheo **0.6.0**. Bring it up to **rheo
0.6.4**: first re-apply the old repo's unmerged `feat/0.6.3` additions (step 0), then add what 0.6.1, 0.6.3
and 0.6.4 changed and fix the one statement that is now wrong (steps 1–7).

**Source of truth** (read these, do not guess behaviour), all in this repo:
- `changelog.md`: sections `0.6.2`, `0.6.3`, `0.6.4` (there is no `0.6.1` section; its changes are described below).
- `docs/contract.md`: "Project-supplied sys.inputs" (`rg -n 'Project-supplied' docs/contract.md`), the `synthesized`
  field (`rg -n 'synthesized' docs/contract.md`) and "Dev-server rehydrate protocol" (`rg -n 'rehydrate protocol' docs/contract.md`).
- `crates/core/src/config/packages.rs` (the `[packages.<ns>]` table and its validation errors) and
  `crates/core/src/config/mod.rs` (`MarrowConfig`; `rg -n 'struct MarrowConfig' crates`).

This bird describes 0.6.4. If `changelog.md` has since gained an `Unreleased`/`0.7.0` section that changes one of
these keys again, still write the 0.6.4 behaviour here; the next bird updates it.

Match `SKILL.md`'s existing register: short imperative bullets, a TOML or Typst example where a key is
introduced, and gotchas called out. Do not restructure existing sections.

## Step 0: re-apply `feat/0.6.3`

The old `rheo-author` repo (GitHub `https://github.com/freecomputinglab/rheo-author`, archived) has an unmerged
branch `feat/0.6.3` whose `SKILL.md` documents `[spine] auto_index` and `rheo-index()` (+43 lines in `## Spines`
and nearby). The local checkout `/home/lox/code/_tangled/rheo-author` no longer exists, so fetch both versions from
GitHub's raw URLs (verified 2026-12-10: both branches exist and the raw URLs answer 200). Needs network. Read
them, never edit the archived repo.

1. Check `SKILL.md` is still exactly the old repo's `main` (it should be, unless someone already edited it):
   ```sh
   curl -fsSL https://raw.githubusercontent.com/freecomputinglab/rheo-author/main/SKILL.md | cmp - SKILL.md
   ```
2. If `cmp` printed nothing, replace the file with the branch's version:
   ```sh
   curl -fsSL https://raw.githubusercontent.com/freecomputinglab/rheo-author/feat/0.6.3/SKILL.md -o SKILL.md
   ```
   If `cmp` reported a difference, instead apply the branch's diff on top: fetch both versions into a scratch
   directory (`d=$(mktemp -d)`; `curl -fsSL .../main/SKILL.md -o "$d/main.md"` and
   `curl -fsSL .../feat/0.6.3/SKILL.md -o "$d/feat.md"`, same URLs as above), then
   `diff -u "$d/main.md" "$d/feat.md" | patch SKILL.md`, by hand if it does not apply cleanly, and say so in the
   bank message. If `curl` fails (no network, non-200), stop and report that rather than guessing the content.
3. Bank this step on its own before steps 1–7.

## Changes to make, by section

These are numbered steps 1–7, done after step 0.

Each site below has an anchor; run the command from the repo root. Line numbers are as of filing, after step 0 (about 970 lines).

1. **`## CLI`** (`rg -n '^## CLI' SKILL.md`, ~L13):
   - Add `--input KEY=VALUE` to the "Flags on both `compile` and `watch`" list: repeatable, splits on the first
     `=`, string values only, overrides the same key from `[inputs]`, and the key `rheo-context` is reserved and rejected.
   - Extend the `rheo clean` bullet (`rg -n 'rheo clean \[path\]' SKILL.md`): `--packages` also deletes this
     project's cached `[packages]` checkouts and downloads; nothing does that during a build.
   - Extend the `rheo watch` bullet (`rg -n 'rheo watch <path>' SKILL.md`): an edit that touches only `.typ`
     files now morphs the open page in place (keeps scroll, focus, open `<details>`, media) instead of reloading;
     a rebuild that touches assets still reloads. (0.6.4)
2. **`## rheo.toml`** (`rg -n '^## rheo.toml' SKILL.md`, ~L53):
   - Change `version = "0.6.0"` (`rg -n 'version = "0.6.0"' SKILL.md`: two hits; change **only** the one in this
     section, ~L58, not `min_version` at ~L631) to `version = "0.6.4"`.
   - Add an `[inputs]` table: string values seeding `sys.inputs`, overridden per key by `--input`
     (example: `rookery-exclude`, which is what the rookery package reads).
3. **`## Assets`** (`rg -n '^## Assets' SKILL.md`, ~L157): one line saying `copy` globs support brace
   alternation, e.g. `assets/*.{png,jpg}`, and that copy and watch now use the same glob engine (0.6.3).
4. **`rheo-context()` fields** (`rg -n '^### .rheo-context' SKILL.md`, ~L481; the `spine-flat` bullet is
   `rg -n -- '- `spine-flat`' SKILL.md`): add `synthesized` — `true` on a `spine`/`spine-flat` entry whose landing
   page rheo generated (auto_index); its `path` is notional, so never `read()` it; group nodes are always `false`.
   Also change the illustrative `"0.6.0"` in the `rheo-version` bullet (`rg -n 'own semver string' SKILL.md`) to `"0.6.4"`.
5. **`[spine] prelude`**: it is mentioned in passing (~L92, ~L605) but has no section. Add a short
   `### [spine] prelude` subsection inside `## Spines` (`rg -n '^## Spines' SKILL.md`, ~L80), placed after
   the existing auto_index text: a `[spine] prelude = "_lib/prelude.typ"` example; the file is prepended to every
   vertebra after rheo's own `rheo-context()`/`rheo-index()` bindings; its imports are root-absolute; the file must
   live **outside** `content_dir` (and is excluded from the content scan); an unreadable prelude path is a fatal
   error; `[pdf.spine] prelude` overrides per format. Unlike marrow, a prelude gives lexical scope. Also note: a
   landing file removed via `exclude` becomes a group node and is not re-synthesized.
6. **`## Packages`** (`rg -n '^## Packages' SKILL.md`, ~L613). Add, in this order:
   - **`[packages.<ns>]` namespaces (0.6.1, extended 0.6.3).** One source per namespace:
     `repo = "<git URL>"` with optional `rev`/`tag`/`branch` (precedence rev > tag > branch, losers warned,
     default branch `main`) and `subdir`; or `releases = "<owner>/<repo>"` (GitHub shorthand) or a URL template
     containing `{name}` and `{version}`; or `path = "../pkgs"` (0.6.3): a directory of `<name>/<version>/`
     read in place, relative to `rheo.toml`'s folder, no cache, watched by `rheo watch`. Resolution order:
     a configured namespace, then built-in `@rheo`, then Typst Universe; `[packages.rheo]` overrides the built-in.
     List the validation errors from `packages.rs` (both or neither source, a ref key with `releases`, a namespace
     that is not a Typst identifier, `subdir` escaping the repo, a template missing a placeholder).
   - **Caching:** `repo` sources are cached per resolved commit (one `ls-remote` per build); `releases` sources
     cache under rheo's own cache dir keyed by host, not Typst's package cache, so a hand-placed copy in Typst's
     cache no longer shadows a release (use `path =` for local work). (0.6.4)
   - **Package JS in `rheo watch` (0.6.4):** a package's scripts must opt in to surviving a morph with
     `js_rehydrate = true` under `[tool.rheo.<format>]` and by pushing a callback onto `window.__rheoRehydrate`;
     if any script on the page has not opted in, the page reloads as before. Take the details from the contract's
     rehydrate protocol section.
   - **Transitive assets (0.6.4):** rheo now follows a package's own `@`-imports breadth-first, so a dependency's
     CSS/JS is contributed too; the project's direct imports keep their order first. Adjust the existing sentence
     "pulls in its `js_scripts`, `css_stylesheet`, and `copy` entries" (`rg -n 'pulls in' SKILL.md`) so it no longer
     implies direct imports only.
   - **`[tool.rheo.source.<format>]`:** for a package served from a `repo`, this block overrides
     `[tool.rheo.<format>]` and allows `js_scripts` as a list and `js_module = true` (a `<script type="module">`).
     A built package served from a ref with no source block and no `dist/` is a build error. This is
     package-author facing and absent from the changelog: confirm it in `crates/core/src/packages/manifest.rs`
     (`rg -n 'js_module' crates/core/src/packages`) and **skip this bullet if it is not there**.
7. **`## Marrow`** (`rg -n '^## Marrow' SKILL.md`, ~L697). The sentence "override with a top-level
   `marrow = "..."` key" (`rg -n 'override with a top-level' SKILL.md`; this anchor disappears once fixed) is
   **wrong since 0.6.3**. Replace it with:
   - `.marrow.prologue.typ` (inlined before every `#document`) and `.marrow.epilogue.typ` (after); either one
     outranks a bare `.marrow.typ`, which is then not read at all.
   - a `[marrow]` table: `file` (override the bare filename, resolved against `content_dir`) and
     `position = "epilogue"` (default) or `"prologue"`, for the project's own bare `.marrow.typ`.
   - the old top-level `marrow` key and `dot_marrow_is_epilogue`/`marrow_prologue` are retired with a warning,
     and `rheo migrate` converts them.
   - In `### Package marrow` (`rg -n '^### Package marrow' SKILL.md`): a package's bare `.marrow.typ` is always an epilogue.

## Must stay as they are

- "Requires rheo >= 0.6.0" in `## Feeds` (`rg -n 'Requires rheo >= 0.6.0' SKILL.md`): a floor, not the current version.
- "### Removed in 0.6.0" (`rg -n 'Removed in 0.6.0' SKILL.md`): history.
- `min_version = "0.6.0"` in `### [tool.rheo] min_version` (`rg -n 'min_version = "0.6.0"' SKILL.md`): an example floor.
- All package versions (`@rheo/rookery:0.5.0` and so on).

## Not this bird

- Edit nothing outside `skills/rheo-author/SKILL.md`: not its `README.md`, not `changelog.md`, not any crate.
- Nothing from the changelog's `Unreleased`/0.7.0 section (`rheo-spine`, ligaments, `[watch] narrow`, `rheo lsp`, ...):
  that is the next bird.
- Do not document 0.6.2's marrow bugfix or 0.6.3's memory/debounce change; they change nothing an author writes.
- Do not invent keys or behaviour: if a source file contradicts this bird, follow the source and say so in the bank message.

## Verify

Run from `skills/rheo-author/`:

0. `rg -n -e 'auto_index' -e 'rheo-index' SKILL.md` hits (step 0 landed).
1. `rg -c 'version = "0.6.4"' SKILL.md` prints `1`, and `rg -n 'min_version = "0.6.0"' SKILL.md` still hits.
2. `rg -n -e '--input' -e '\[inputs\]' -e 'clean --packages|--packages' SKILL.md` hits all three.
3. `rg -n -e '\[packages\.' -e 'path = "' -e 'js_rehydrate' -e 'synthesized' SKILL.md` hits each pattern.
4. `rg -n -e 'marrow\.prologue\.typ' -e '\[marrow\]' -e '### \[spine\] prelude' SKILL.md` hits each pattern,
   and `rg -n 'override with a top-level' SKILL.md` prints nothing.
5. `rg -n 'Requires rheo >= 0.6.0' SKILL.md` and `rg -n 'Removed in 0.6.0' SKILL.md` each still hit.