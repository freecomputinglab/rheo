---
id: rh-release-contents-panel-0-2-5-without-44e6ac8e
short-id: '44'
title: Release contents-panel 0.2.5 without empty panel bodies
created-at: 2026-12-31T17:03:35+01:00
priority: 3
labels:
- fix-contents-panel-empty-body
deps:
- blocked-by:rh-flatten-rheo-packages-to-the-latest-c9453f76
closed: true
closed-at: 2026-12-31T17:08:18+01:00
---
## Why

In a contents stack, a panel with no rows (`panel(..., min-entries: 0)` with no entries; in a book, a chapter with no sections) gets an empty `<div class="rheo-panel-body …">` under its hat. Its padding and borders leave a blank sliver under the hat, so the hat looks raised next to the folded hats around it. This shows in the bower Dropshot book, which imports `@rheo/contents-panel:0.2.4`. `contents.css` already styles a hat with no body as a complete box (`.rheo-panel-header:not(:has(+ .rheo-panel-body))`), so only the emitter is wrong.

The fix was already written and tested once, but against the old, already-published `contents-panel/0.2.2`, which the flatten bird `rh-flatten-rheo-packages-to-the-latest-c9453f76` deletes. This bird applies it to the current package and releases it as **0.2.5**. That bird must land first: this one assumes the flat layout, `packages/contents-panel/` with `typst.toml` declaring 0.2.4.

**The rule:** when a panel or frame has no body content (`body == none`), the emitter writes its hat and no body element.

## Steps

All paths are relative to the rheo repository root.

1. **Bump the version in place.** From `packages/`, run `just bump contents-panel 0.2.4 0.2.5`. After the flatten bird, `bump` edits `typst.toml`, `package.json` and every `@rheo/contents-panel:0.2.4` spec inside the package in place. Afterwards `rg -n '^version' packages/contents-panel/typst.toml` must show `0.2.5`. If `bump` doesn't take these arguments, read its recipe and adapt. If it still copies a directory, stop and report: the flatten bird didn't land as expected.
2. **The emitter.** In `packages/contents-panel/src/panel.typ`, inside `_frame`, find the body closure with `rg -n 'body: \(index, hat-id, place: \(:\)\) =>' packages/contents-panel/src` (one hit). Change its first line to:
   ```
       body: (index, hat-id, place: (:)) => if body == none { none } else {
   ```
   keeping the rest of the closure as it is (it already ends in a `}` that now closes the `else`). That was the whole source change last time. `contents.js` already tolerates a panel with no body, so leave it alone.
3. **The demo checks.** `packages/contents-panel/demo/rheo/check.sh` asserts that every panel has a body, and three places need updating. The diff below is the same change made last time against the 0.2.2 copy of this file. The 0.2.4 file differs, so apply the *intent* by hand, not the patch:
   - **6h, `stack.html`:** panel 2 "Later" has a hat and no body. The scroller holds five divs, not six. `want` loses `("rheo-panel-body", "2")`. The `aria-labelledby` loop pairs each body with the hat of the same `data-panel`, instead of stepping by two. Add an assertion that panel 2 has no body, and a one-line comment saying a panel with no rows has a hat and no body.
   - **`book-2.html`** (panels Preface and Appendix) and **`one-book.html`** (panel End) have no rows either. Update their body counts and folded lists, and skip panels without a body in the body-versus-hat `data-state` comparisons.
   - If `just check` reports other failures caused only by a missing body on a rowless panel, update them the same way. A failure about anything else is a real regression: report it, don't bend the assertion.

The previous change, for reference (against `0.2.2`, line numbers stale):

```diff
diff --git a/packages/contents-panel/0.2.2/demo/rheo/check.sh b/packages/contents-panel/0.2.2/demo/rheo/check.sh
index ad70b30ae6..6f7f23f059 100755
--- a/packages/contents-panel/0.2.2/demo/rheo/check.sh
+++ b/packages/contents-panel/0.2.2/demo/rheo/check.sh
@@ -324,19 +324,23 @@ super().__init__()
         fail(f"stack.html: expected three rheo-panel-header, found {len(hats)}")
     stacks = scroll_children(sh)
     kids = stacks[0] if stacks else []
-    if [t for t, _ in kids] != ["div"] * 6:
-        fail(f"stack.html: the scroller's children should be six divs, got {[t for t, _ in kids]}")
+    if [t for t, _ in kids] != ["div"] * 5:
+        fail(f"stack.html: the scroller's children should be five divs, got {[t for t, _ in kids]}")
+    # A panel with no rows has a hat and no body.
     want = [("rheo-panel-header", "0"), ("rheo-panel-body", "0"), ("rheo-panel-header", "1"),
-            ("rheo-panel-body", "1"), ("rheo-panel-header", "2"), ("rheo-panel-body", "2")]
+            ("rheo-panel-body", "1"), ("rheo-panel-header", "2")]
     got = [(next((c for c in classes(a) if c in ("rheo-panel-header", "rheo-panel-body")), None),
             a.get("data-panel")) for _, a in kids]
     if got != want:
-        fail(f"stack.html: not a flat run of hat, body per panel: {got}")
+        fail(f"stack.html: not a flat run of hat, body per panel (the last panel has no body): {got}")
     # Each body is labelled by its own hat.
-    for i in range(0, len(kids) - 1, 2):
-        hat, body = kids[i][1], kids[i + 1][1]
-        if not hat.get("id") or body.get("aria-labelledby") != hat.get("id"):
-            fail(f"stack.html: panel {i // 2}'s body is not aria-labelledby its hat")
+    hat_of = {a.get("data-panel"): a for _, a in kids if "rheo-panel-header" in classes(a)}
+    for _, body in kids:
+        if "rheo-panel-body" not in classes(body):
+            continue
+        hat = hat_of.get(body.get("data-panel"))
+        if hat is None or not hat.get("id") or body.get("aria-labelledby") != hat.get("id"):
+            fail(f"stack.html: panel {body.get('data-panel')}'s body is not aria-labelledby its hat")
     # Panel order: Earlier, the page's own, Later.
     titles = re.findall(r'<span class="rheo-panel-title">(?:<a [^>]*>)?([^<]*)', sh)
     if titles != ["Earlier", "Stack demo", "Later"]:
@@ -345,11 +349,8 @@ super().__init__()
     if len(re.findall(r'rheo-contents-hat', sh)) != 1:
         fail("stack.html: rheo-contents-hat should be on the page's own hat only")
     # The third panel: a hat and no rows.
-    m = re.search(r'<div class="rheo-panel-body[^"]*" data-panel="2"[^>]*>(.*?)</div>\s*</nav>', sh, re.S)
-    if not m:
-        fail("stack.html: no body for the third panel")
-    elif "rheo-contents-item" in m.group(1):
-        fail("stack.html: the third panel has rows")
+    if re.search(r'rheo-panel-body[^>]*data-panel="2"', sh):
+        fail("stack.html: the third panel, with no rows, has a body")
     # "Earlier"'s hat links to the page its rows come from.
     if not re.search(r'<span class="rheo-panel-title"><a href="entries-target\.html#', sh):
         fail("stack.html: the Earlier hat does not link to entries-target.html")
@@ -384,13 +385,14 @@ super().__init__()
     states = [a.get("data-state") for a in hats]
     if states != ["read", "read", "current", "unread", "unread"]:
         fail(f"book-2.html: hat states should be read, read, current, unread, unread — got {states}")
-    if [a.get("data-state") for a in bodies] != states:
+    # Preface and Appendix have no rows, so a hat and no body.
+    if [a.get("data-state") for a in bodies] != states[1:4]:
         fail("book-2.html: a body's data-state differs from its hat's")
     labels = [a.get("data-label") for a in hats]
     if labels != ["Preface", "Book one", "Book two", "Book three", "Appendix"]:
         fail(f"book-2.html: hats out of order, or a data-label missing: {labels}")
     folded = [("rheo-panel-folded" in classes(a)) for a in bodies]
-    if folded != [True, True, False, True, True]:
+    if folded != [True, False, True]:
         fail(f"book-2.html: only the page's own body should be open, folded = {folded}")
     strips = [("rheo-panel-strip" in classes(a)) for a in hats]
     if strips != [True, False, False, False, True]:
@@ -432,10 +434,11 @@ super().__init__()
     states = [a.get("data-state") for a in hats]
     if states != ["current", "unread", "unread", "unread"]:
         fail(f"one-book.html: hat states should be current, unread, unread, unread — got {states}")
-    if [a.get("data-state") for a in bodies] != states:
+    # End has no rows, so a hat and no body.
+    if [a.get("data-state") for a in bodies] != states[:3]:
         fail("one-book.html: a body's data-state differs from its hat's")
     folded = [("rheo-panel-folded" in classes(a)) for a in bodies]
-    if folded != [False, True, True, True]:
+    if folded != [False, True, True]:
         fail(f"one-book.html: only the first body should be open, folded = {folded}")
     # No live markup on a stack that is not live.
     for page in ("book-2.html", "stack.html", "index.html"):
```

## Non-goals

- Never delete, overwrite or republish anything on releases.ohrg.org, and don't run the publish workflow's commands. Publishing 0.2.5 happens when the maintainer pushes `main`.
- Don't change CSS, `contents.js`, or what a panel with rows emits.
- Don't touch other packages, the bower repository or the rookery repository.

## VERIFY

1. `rg -n '^version = "0.2.5"' packages/contents-panel/typst.toml` hits, and from `packages/`, `just check-versions` passes.
2. From `packages/contents-panel/`: `nix develop "$PWD" -c just check` passes. (A bare `just check` can't run pnpm on this NixOS machine.)
3. `rg -o 'rheo-panel-body[^>]*data-panel="2"' packages/contents-panel/demo/rheo/build/html/stack.html` prints nothing, and `rg -c 'rheo-panel-header[^>]*data-panel="2"' packages/contents-panel/demo/rheo/build/html/stack.html` finds the hat.

## Human follow-up (not part of VERIFY)

Push rheo's `main`. `packages-publish.yml` then publishes `contents-panel-0.2.5`. After that, bower's `packages/docsite/0.1.0/src/lib.typ` can import `@rheo/contents-panel:0.2.5`.

Touches: packages/contents-panel/src/panel.typ, packages/contents-panel/demo/rheo/check.sh, packages/contents-panel/typst.toml, packages/contents-panel/package.json, packages/contents-panel/readme.md, packages/contents-panel/.envrc