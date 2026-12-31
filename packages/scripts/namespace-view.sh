#!/usr/bin/env bash
# Builds `packages/.namespace/rheo/<name>/<version>`, a symlink farm over
# `packages/` keyed by what each package's `typst.toml` declares, and prints its
# absolute path. Typst resolves `@rheo/<name>:<version>` at
# `<ns>/<name>/<version>`, and the repo keeps one flat `packages/<name>/` per
# package, its version declared only in its manifest.
#
# Rebuilt from scratch on every run into a generation directory. The view is a
# symlink to the current generation, replaced by one rename, so a concurrent
# reader sees either the old or the new view, never neither.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
view="$root/.namespace/rheo"
mkdir -p "$root/.namespace"
tmp="$(mktemp -d "$root/.namespace/.rheo.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT

for manifest in "$root"/*/typst.toml; do
    [ -f "$manifest" ] || continue
    dir="${manifest%/typst.toml}"
    name=$(sed -n 's/^name = "\([^"]*\)".*/\1/p' "$manifest" | head -n1)
    version=$(sed -n 's/^version = "\([^"]*\)".*/\1/p' "$manifest" | head -n1)
    if [ -z "$name" ] || [ -z "$version" ]; then
        echo "namespace-view: $manifest declares no name/version" >&2
        exit 1
    fi
    link="$tmp/$name/$version"
    if [ -e "$link" ] || [ -L "$link" ]; then
        echo "namespace-view: @rheo/$name:$version is claimed by both $(readlink "$link") and $dir" >&2
        exit 1
    fi
    mkdir -p "$tmp/$name"
    ln -s "$dir" "$link"
done

prev=$(readlink "$view" 2>/dev/null || true)
# A real directory left by an older run cannot be renamed over; removing it is
# a one-time, non-atomic migration.
if [ -d "$view" ] && [ ! -L "$view" ]; then
    rm -rf "$view"
fi
ln -s "$(basename "$tmp")" "$tmp.link"
mv -T "$tmp.link" "$view"
if [ -n "$prev" ]; then
    rm -rf "$root/.namespace/$prev"
fi
trap - EXIT
echo "$view"
