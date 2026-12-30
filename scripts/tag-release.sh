#!/usr/bin/env bash
# Tags Tangled's main as vX.Y.Z (the version in its Cargo.toml), with that
# version's changelog section as the message, then asks before pushing the tag.
# Usage: tag-release.sh [--dry-run]   --dry-run prints what it would tag and stops.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
# Found by URL, since checkouts name it differently (`origin`, `tangled`). A
# Tangled SSH remote may name the repository by its DID instead of its path.
remote=$(jj git remote list | awk '$2 ~ /tangled\.org[:\/]fcl\.ohrg\.org\/rheo(\.git)?$/ || $2 ~ /tangled\.org:did:plc:duht2ot2akz3dqvktfu6bwxy$/ {print $1; exit}')
[ -n "$remote" ] || { echo "no git remote points at tangled.org/fcl.ohrg.org/rheo" >&2; exit 1; }

jj git fetch --remote "$remote"
commit=$(jj log -r "main@$remote" --no-graph -T commit_id)
version=$(.github/scripts/release-mode.sh version <(jj file show -r "main@$remote" Cargo.toml))
tag="v$version"

# The section runs from its `# <version>` heading (bare, or followed by a space) to the next top-level heading.
notes=$(jj file show -r "main@$remote" changelog.md |
  awk -v h="# $version" '($0 == h || index($0, h " ") == 1) {f = 1; print; next} f && /^# / {exit} f')
[ -n "$notes" ] || { echo "changelog.md on main@$remote has no '# $version' section" >&2; exit 1; }

echo "$tag -> $commit ($(jj log -r "main@$remote" --no-graph -T 'description.first_line()'))"
echo "message: $(printf '%s\n' "$notes" | head -1) ($(printf '%s\n' "$notes" | wc -l) lines)"
[ "${1:-}" != --dry-run ] || exit 0

if git rev-parse -q --verify "refs/tags/$tag" >/dev/null; then
  echo "$tag already exists locally" >&2
  exit 1
fi
# verbatim: the default cleanup drops every line starting with `#`, i.e. the headings.
printf '%s\n' "$notes" | git tag -a "$tag" --cleanup=verbatim -F - "$commit"

read -rp "Push $tag to $remote? [y/N] " answer
[ "$answer" = y ] || { echo "not pushed; push later with: git push $remote $tag"; exit 0; }
git push "$remote" "$tag"
