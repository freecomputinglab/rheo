---
id: rh-link-project-css-after-package-css-ec014c2f
short-id: ec
title: Link project CSS after package CSS
created-at: 2026-12-14T12:59:30+01:00
priority: 3
labels:
- feat-custom-stylesheet
deps: []
closed: true
closed-at: 2026-12-26T15:55:41+01:00
---
## Goal

A stylesheet the project names in `rheo.toml` (`[html.assets] css_stylesheet = "..."`) must be linked **after** every package's stylesheet, so that the project's rules win the CSS cascade over a package's rules of equal specificity. Today it is linked **before** them, so a package (such as bower's `@bower/docsite` skin) silently overrides the project's own theme.

## Why

In the HTML output, each resolved stylesheet becomes one `<link rel="stylesheet">` in the order `AssetResolver::resolve` returns them. That order comes from `gather_entries`, which builds its list in this order:
1. the project's own `[[html.assets]]` entries (`AssetSource::User`),
2. then each package's `css_stylesheet` (`AssetSource::Package`),
3. then, only when there were no User entries, the project-root convention `style.css` (`AssetSource::ProjectDefault`).

So the convention `style.css` already loads after the packages, but an explicitly named project stylesheet loads before them. That is inconsistent, and it is the wrong way round for theming: a downstream project (bower) wants to hand rheo an author's theme CSS that overrides the package's CSS. Project CSS must come last in both cases.

## Locate

- `gather_entries` in `/home/lox/code/_tangled/fcl.ohrg.org/rheo/crates/core/src/assets/mod.rs` (about line 98). Anchors, each one hit:
  - `rg -nF 'let mut entries: Vec<AssetEntry' /home/lox/code/_tangled/fcl.ohrg.org/rheo/crates`: the User entries collected first (line 103).
  - `rg -nF 'for pkg in package_blocks {' /home/lox/code/_tangled/fcl.ohrg.org/rheo/crates`: the package loop appended after (line 113).
- The doc comment directly above `gather_entries` (begins "Gather every candidate source for `asset_config`").
- `rg -nF '## Asset precedence' /home/lox/code/_tangled/fcl.ohrg.org/rheo/docs`: one hit, `docs/contract.md` (line 591).
- Existing tests in the same file's `mod tests`: `test_resolve_assets_user_and_package_stack_css` (about line 1323) and `test_resolve_assets_project_default_survives_package_presence` (about line 1399). Both use `paths.contains(..)`. No existing test asserts order, so none should break.

If an anchor is not found, widen the search to `/home/lox/code/_tangled/fcl.ohrg.org/rheo`. If it is still missing, stop and report; do not recreate the code.

## Steps

1. In `gather_entries`, build the list so that **package entries come first**, then the User entries, then (unchanged rule: only when there are no User entries) the `ProjectDefault` entry. One way:
   - collect the package entries into `entries` first;
   - then extend with the User entries;
   - keep the "no User entry → push ProjectDefault" check as it is. It inspects `entries` for any `AssetSource::User`, so it still works after reordering.
2. Update the doc comment above `gather_entries` to state the order and why: packages first, then the project, so that project CSS and JS override package CSS and JS in the cascade.
3. Add a unit test in the same `mod tests`, named `test_resolve_assets_project_css_links_after_package_css`. Model it on `test_resolve_assets_user_and_package_stack_css`, but:
   - use `dest: None` for both the user block and the package block;
   - name the user file `theme.css` (written at the project root);
   - name the package file `index.css` (written in `pkg/`).

   Then assert the **order** of `built_relative_path`s: the index of the package css is less than the index of `theme.css`. Grouping (`group_entries`) is by (dest, resolution root) and preserves first-seen order, so the reorder is what makes this pass. Run the test before step 1 if convenient, to see it fail.
4. Add a test that a project-root `style.css` (ProjectDefault) also comes after the package css. Either add an order assertion to `test_resolve_assets_project_default_survives_package_presence` or write a small new test.
5. In `docs/contract.md` under `## Asset precedence`, add one short paragraph: package stylesheets and scripts are linked before the project's own (whether named in `[[html.assets]]` or the `style.css`/`index.js` convention), so the project's rules win the cascade.

## Non-goals

- Do not change which assets are included or suppressed (the `rheo-default.css` fallback logic stays as is).
- Do not change `group_entries`, the HTML plugin (`crates/html/src/lib.rs`), or JS module/rehydrate handling.
- Do not reorder package entries among themselves.

## Verify

```bash
cd /home/lox/code/_tangled/fcl.ohrg.org/rheo
cargo test -p rheo-core assets   # the new order tests pass, existing ones still pass
just lint
just test
```

If `-p rheo-core` is not the crate's package name, read `crates/core/Cargo.toml` for the `name` and use that.

Touches: crates/core/src/assets/mod.rs, docs/contract.md