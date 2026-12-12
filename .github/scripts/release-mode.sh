#!/usr/bin/env bash
# Decides what a release workflow does, and prints one word on stdout:
#
#   publish  a pushed tag vX.Y.Z whose version is not published yet
#   skip     anything else (a tag already published, a push that is not a tag)
#
# Usage:
#   release-mode.sh version [<file>]       print the rheo version from Cargo.toml, or <file> (no cargo needed)
#   release-mode.sh zips <target>...       "published" = every rheo-<target>.zip is on releases.ohrg.org
#   release-mode.sh crates                 "published" = crates.io has the version
#
# The version in Cargo.toml decides: a tag that does not match it fails, and a
# tag whose artifacts are already published skips. Reasons go to stderr.
set -euo pipefail

BUCKET_PREFIX="tangled/fcl.ohrg.org/rheo"

version() {
  # Read it from Cargo.toml directly: no cargo needed.
  awk -F'"' '/^\[workspace\.package\]/ {f=1; next} f && /^\[/ {exit} f && /^version[[:space:]]*=/ {print $2; exit}' "${1:-Cargo.toml}"
}

# crates.io answers 200 (published) or 404 (not). Anything else is an error,
# not a licence to publish.
crate_published() { # <crate> <version>
  local code
  code=$(curl -sS -A rheo-release -o /dev/null -w '%{http_code}' \
    "https://crates.io/api/v1/crates/$1/$2")
  case "$code" in
    200) return 0 ;;
    404) return 1 ;;
    *) echo "crates.io answered $code for $1 $2" >&2; exit 1 ;;
  esac
}

zip_published() { # <target> <version>
  local out
  if out=$(aws s3api head-object --bucket releases \
    --key "$BUCKET_PREFIX/v$2/rheo-$1.zip" --endpoint-url "$R2_ENDPOINT" 2>&1); then
    return 0
  fi
  case "$out" in
    *"Not Found"* | *404* | *NoSuchKey*) return 1 ;;
    *) echo "head-object failed for rheo-$1.zip: $out" >&2; exit 1 ;;
  esac
}

main() {
  local kind=${1:?usage: release-mode.sh version|zips <target>...|crates}
  shift || true
  if [ "$kind" = version ]; then
    version "$@"
    return
  fi

  local v event=${GITHUB_EVENT_NAME:-}
  v=$(version)

  case "$event" in
    push)
      if [ "${GITHUB_REF_TYPE:-}" != tag ]; then
        echo "push to ${GITHUB_REF_TYPE:-?} ${GITHUB_REF_NAME:-?}, not a tag: skip" >&2
        echo skip
        return
      fi
      if [ "${GITHUB_REF_NAME:-}" != "v$v" ]; then
        echo "tag ${GITHUB_REF_NAME:-} does not match Cargo.toml version $v" >&2
        exit 1
      fi
      local missing=0 t
      case "$kind" in
        zips)
          for t in "$@"; do zip_published "$t" "$v" || missing=1; done ;;
        crates)
          crate_published rheo "$v" || missing=1 ;;
        *) echo "unknown kind $kind" >&2; exit 2 ;;
      esac
      if [ "$missing" = 1 ]; then
        echo publish
      else
        echo "v$v is already published: skip" >&2
        echo skip
      fi
      ;;
    *)
      echo "unsupported GITHUB_EVENT_NAME '$event': skip" >&2
      echo skip
      ;;
  esac
}

main "$@"
