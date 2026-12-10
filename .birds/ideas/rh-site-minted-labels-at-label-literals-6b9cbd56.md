---
id: rh-site-minted-labels-at-label-literals-6b9cbd56
short-id: '6'
title: Site minted labels at label literals
created-at: 2026-12-10T08:58:49+01:00
priority: 3
labels:
- fix-lsp-waterline
deps: []
closed: true
closed-at: 2026-12-10T09:03:48+01:00
---
## Problem

When a template mints a label from a **label literal** the author passed in, go-to-definition and hover on a reference to that label land on line 1, column 0 of the page, not on the literal.

Real case (waterline, `rookery/nest/people.typ` line 52): `#person(<whye-teh-yee>, title: [Yee Whye Teh])[...]`. The `person` template turns the literal `<whye-teh-yee>` into the compiled label `idea:whye-teh-yee`. `@idea:whye-teh-yee` in another page then jumps to `people.typ` 0:0, and hover says "`nest/people.typ`, line 1".

Cause, in `crates/core/src/labels.rs`, `Sites::site`. A compiled label's site is the first of:
1. `authored(span)`. This fails, because the element's span is in template code.
2. A page handle.
3. `AuthorString::find(name, &page.source)`, which is the longest **string literal** on the element's page whose value the label name ends with, at a segment boundary (`is_suffix`: the remaining head is empty or ends in `:`, `.`, `-` or `/`).
4. `page_start`, which gives range `0..0`.

`AuthorString::find` only considers `SyntaxKind::Str` nodes. `<whye-teh-yee>` is a `SyntaxKind::Label` node, so step 3 misses and step 4 gives 0:0.

## Decision

Extend `AuthorString::find` so it also considers label-literal nodes (`SyntaxKind::Label`). Compare the label's name, which is the text between `<` and `>` (`node.cast::<ast::Label>().map(|l| l.get())`), with `is_suffix`, exactly as string values are compared. Ranking stays the same: the longest value wins, and on a tie the earliest offset wins. The candidate's range is the whole node's `node.range()`, brackets included. That is consistent with string literals, whose range includes the quotes.

## Locate by anchor (run from the flight root; paths and lines are hints as of filing)

- `rg -nF 'node.kind() == SyntaxKind::Str' crates`: one hit, `crates/core/src/labels.rs:250`, inside `impl AuthorString` / `fn find`. This is the condition to widen.
- `rg -nF 'fn is_suffix' crates`: one hit, labels.rs:264. Reuse it unchanged.
- `rg -nF 'let range = AuthorString::find(name, &page.source)?;' crates`: labels.rs:214, `Sites::site`. Its doc comment above (`/// The first of: ...`) says "the string literal the label's name ends with". Update it to "the string or label literal".
- `rg -nF '/// A string literal whose value a label' crates`: the doc comment on `struct AuthorString`. Update it to mention label literals.
- `rg -nF 'fn check_indexes_a_code_minted_label_at_the_authors_string' crates`: one hit, `crates/core/src/build.rs:6168`, in the test module. This is the model for the new test. It uses the helpers `write_vertebra`, `checked(root, &["a"], &[])` and `site_text(root, site)`.
- `rg -nF 'fn author_string_matches_a_segment_suffix' crates`: labels.rs:277. This is the unit-test model in labels.rs's test module.

## Steps

1. In `AuthorString::find`, accept a node when it is either a `Str` whose value `is_suffix(name, value)`, or a `Label` whose name `is_suffix(name, label_name)`. Keep one `best` selection for both kinds. Restructure the `if` so each kind computes its comparison string, then shares the ranking.
2. Update the two doc comments named above.
3. Add a unit test in labels.rs's test module that calls `AuthorString::find("idea:whye", "#p(<whye>)\n")` and asserts that the returned range slices the source to `"<whye>"`. Add a second test that a longer matching string literal still beats a shorter label literal, so the ranking is unchanged.
4. In build.rs's test module, add `check_indexes_a_label_minted_from_an_authors_label_literal`, next to the string test. Copy that test, with lib.typ `#let mk(l) = [#figure([], kind: "x", supplement: none)#label("ns:" + str(l))]` and vertebra `#import "/lib.typ": mk\n#mk(<beads>)\n`. Assert that `checked.1.get("ns:beads")`'s site file is `content/a.typ` and that `site_text` is `"<beads>"`. **Uncertainty:** this assumes Typst 0.15's `str()` accepts a label and returns its name. If the compile rejects `str(l)`, report it rather than inventing another minting scheme.

## Non-goals

- Do not change `Sites::authored`, the handle branch or `page_start`.
- Do not search pages other than the element's own page.
- Do not make bare `<x>` references resolve to minted labels. That is a separate change (alias lookup) and must not be done here.
- Do not touch `crates/cli`.

## Verify

- `cargo test -p rheo-core --lib labels` passes, including the two new unit tests.
- `cargo test -p rheo-core --lib check_indexes_a_label_minted_from_an_authors_label_literal` passes.
- `cargo test -p rheo-core --lib check_indexes_a_code_minted_label_at_the_authors_string` still passes.
- `just lint` and `just test` pass.

Touches: crates/core/src/labels.rs, crates/core/src/build.rs