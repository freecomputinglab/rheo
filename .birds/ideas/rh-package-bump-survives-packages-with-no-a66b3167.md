---
id: rh-package-bump-survives-packages-with-no-a66b3167
short-id: a66
title: Package bump survives packages with no self-references
created-at: 2026-12-26T16:06:04+01:00
priority: 2
labels:
- austringer
deps: []
closed: true
closed-at: 2026-12-26T16:07:33+01:00
---
## Problem

`just bump PKG OLD NEW` in `packages/Justfile` (`rg -n '^bump PKG OLD NEW' packages/Justfile`) aborts part-way on a package with no path-form self-references. The recipe runs under `set -euo pipefail`, and its path-form step

```
grep -rl --binary-files=without-match "$pkg/$old" "$pkg/$new" \
    | xargs -r sed -i "s|$pkg/$old|$pkg/$new|g"
```

exits 1 when grep finds nothing, so the recipe stops before it rewrites `version = ` in the new `typst.toml` and before `just check-versions`. Cutting `rehydrate` 0.1.0 → 0.1.1 hit this and left the new manifest saying 0.1.0. The `@rheo/$pkg:$old` spec step just above it has the same shape and fails the same way for a package that never names itself. The `stale=` step further down already guards its grep with `{ grep ... || true; }` and a comment saying why.

The recipe also never touches `package.json`: for a package with one, its `"version"` stays at the old number (it had to be bumped by hand for rehydrate 0.1.1).

## Steps

1. Guard both `grep -rl ... | xargs` steps the way the `stale=` step does (`{ grep ... || true; } | xargs -r ...`), so no match is not an error.
2. After the `version = ` rewrite, if `$pkg/$new/package.json` exists, set its top-level `"version"` to `$new` (a `sed` on the first `"version": "..."` line, or `node -e`/`jq` if the devShell has one; check `flake.nix`).
3. Extend `check-versions` (same Justfile) to fail when a package's `package.json` `"version"` differs from its `typst.toml` `version`.

## Verify

In a scratch copy (or the flight), `just bump rehydrate 0.1.1 0.1.2` completes, the new `typst.toml` and `package.json` both say 0.1.2, and `just check-versions` passes; then delete the scratch `rehydrate/0.1.2` before banking.

Touches: packages/Justfile