---
id: rh-rheo-ohrg-org-0-7-0-facts-c18d52e7
short-id: c1
title: 'rheo.ohrg.org: 0.7.0 facts'
created-at: 2026-12-11T11:28:17+01:00
priority: 4
labels:
- docs-0-7-0-facts
deps:
- blocked-by:rh-rheo-ohrg-org-fix-the-migrate-page-aa63754d
closed: true
closed-at: 2026-12-11T11:41:36+01:00
---
## Operator decisions

- 2026-12-11: rheo 0.7.0 ships with the CURRENT hand-written site in `site/` updated for it. The bower book
  ("Rebuild rheo.ohrg.org as a bower book") comes after the release and ports whatever `site/` says then.
  This reverses the 2026-12-10 "do not update the old site" decision.
- Load the `lachlanify` skill before writing any prose a reader of the site will see, and write in its
  documentation register. Match the voice of the page you are editing.
- Facts must hold for rheo 0.7.0, which is `main` as it stands (check against the working tree, not the
  0.6.4 tag). `changelog.md`'s `# Unreleased` section is what 0.7.0 adds.
- Build the site with the rheo from this repo, from `site/`:
  `cargo run -q --manifest-path ../Cargo.toml -- compile .` must build clean (see `site/CLAUDE.md`; never
  run `site/build.sh`).

# Brings rheo.ohrg.org's existing pages up to rheo 0.7.0

Touches: site/pages/rheo-context.typ, site/pages/format-pdf.typ, site/pages/format-html.typ, site/pages/rheotoml.typ, site/pages/packages.typ, site/pages/migrate.typ

## Goal

Every user-visible change under `changelog.md`'s `# Unreleased` heading (which ships as 0.7.0) is either
reflected on the page that it makes wrong or incomplete, or is deliberately left to `docs/contract.md`
with a link. `rheo lsp` itself is the sibling bird "rheo.ohrg.org: document rheo lsp"; leave it to that.

## Items (each is a `##` entry in changelog `# Unreleased`; re-read them before starting)

1. **Breaking: spine moves to `sys.inputs.rheo-spine`.** `site/pages/rheo-context.typ` (~L8-17) shows the
   injected binding as `..sys.inputs.rheo-context,` and says the spine "can also be read in the
   format-global `sys.inputs.rheo-context`". The real binding (root `CLAUDE.md`, "rheo-context") is
   `(handle: ..., metadata-of: rheo-metadata, ..sys.inputs.rheo-context, spine: sys.inputs.rheo-spine.get("spine"), spine-flat: sys.inputs.rheo-spine.get("spine-flat"))`.
   Fix the snippet and prose; say that `ctx: rheo-context()` readers need no change, and how a package
   reading the spine directly falls back on an older rheo. Also check `site/pages/marrow.typ` ~L79, which
   names `sys.inputs.rheo-context` as a source of the spine.
2. **`sys.inputs.rheo-version`** on the rheo-context page (it already lists `rheo-version` ~L74: check
   what it says): detect a rheo build with `"rheo-version" in sys.inputs`; it, `rheo-context`,
   `rheo-spine` and `rheo-ligaments` are reserved and rejected in `[inputs]`/`--input`.
3. **Combined PDF named after its spine title** → `site/pages/format-pdf.typ`.
4. **HTML publishes project images as files; `[html] image_assets = false`** → `site/pages/format-html.typ`
   (and the `[html]` keys on `site/pages/rheotoml.typ` if that page lists them).
5. **`[watch] cache_size`** and **`[watch] narrow`** (`false`/`true`/`"auto"`) → `site/pages/rheotoml.typ`,
   with narrow's safety caveat stated plainly (only safe once every package reads cross-page data through
   ligaments).
6. **Ligaments** (attach/bind/get helpers, `rheo-ligament:` reserved, `sys.inputs.rheo-ligaments` an opaque
   value read with `.get(key)`): a short section on `site/pages/packages.typ` for package authors, saying what
   they are for and linking `docs/contract.md`'s "Ligaments" section on Tangled
   (`https://tangled.org/fcl.ohrg.org/rheo/blob/main/docs/contract.md`). Do not reproduce the protocol.
7. **Migrate page**: if `rheo migrate` gained a 0.7.0 rewrite (check `crates/cli/src/` for the migrate
   table, `rg -n 'migrat' crates/cli/src -l`), add its row to `site/pages/migrate.typ`; if not, nothing.
   The separate bird "Fix the migrate page" owns that page's older rows.

## Not this bird

- No new pages. No URL changes (bird "rheo.ohrg.org: Tangled links and download" does those after the release).
- Do not bump `rheo-version` in `site/pages/index.typ`: it must name a release that exists, so it moves with
  `site/build.sh` after 0.7.0 is tagged.

## VERIFY

1. Site builds clean.
2. `rg -n 'rheo-spine' site/pages` has hits on the rheo-context page; `rg -n 'image_assets|cache_size|narrow' site/pages` has hits.