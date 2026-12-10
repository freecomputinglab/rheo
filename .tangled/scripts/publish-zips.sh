#!/usr/bin/env bash
# Uploads rheo-<target>.zip files to the release site, then keeps the 3 newest
# versions and points latest.txt at the newest.
# Usage: publish-zips.sh <zip>...
# Refuses to run unless release-mode.sh says `publish`. Needs AWS_ACCESS_KEY_ID,
# AWS_SECRET_ACCESS_KEY and R2_ENDPOINT in the environment.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
export AWS_DEFAULT_REGION=auto
base="tangled/fcl.ohrg.org/rheo"

[ "$#" -gt 0 ] || { echo "usage: publish-zips.sh <zip>..." >&2; exit 2; }

targets=()
for zip in "$@"; do
  name=$(basename "$zip" .zip)
  targets+=("${name#rheo-}")
done

mode=$("$here/release-mode.sh" zips "${targets[@]}")
if [ "$mode" != publish ]; then
  echo "release mode is '$mode', not publish: refusing to upload" >&2
  exit 1
fi
version=$("$here/release-mode.sh" version)

for zip in "$@"; do
  aws s3 cp "$zip" "s3://releases/$base/v$version/$(basename "$zip")" --endpoint-url "$R2_ENDPOINT"
done

# Prune to the 3 newest versions. Idempotent, so parallel workflows may all run it.
mapfile -t versions < <(
  aws s3 ls "s3://releases/$base/" --endpoint-url "$R2_ENDPOINT" |
    sed -n 's/^ *PRE \(v[^/]*\)\/$/\1/p' | sort -V
)
count=${#versions[@]}
if [ "$count" -gt 3 ]; then
  for old in "${versions[@]:0:count-3}"; do
    aws s3 rm "s3://releases/$base/$old/" --recursive --endpoint-url "$R2_ENDPOINT"
  done
fi
newest=${versions[$((count - 1))]}
printf '%s\n' "$newest" |
  aws s3 cp - "s3://releases/$base/latest.txt" --content-type text/plain --endpoint-url "$R2_ENDPOINT"
