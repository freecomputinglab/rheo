#!/usr/bin/env bash
# Decides what a release workflow does, and prints one word on stdout:
#
#   publish  a pushed tag vX.Y.Z whose version is not published yet
#   build    a manual run: build, publish nothing
#   skip     anything else (a tag already published, a push that is not a tag)
#
# Usage:
#   release-mode.sh version                print the rheo version from Cargo.toml (no cargo needed)
#   release-mode.sh zips <target>...       "published" = every rheo-<target>.zip is on releases.ohrg.org
#   release-mode.sh crates                 "published" = crates.io has the version
#
# The version in Cargo.toml stands in for GitHub's `release` label: a spindle
# cannot filter on labels or on "merged". Reasons go to stderr.
set -euo pipefail

RELEASES_URL="https://releases.ohrg.org/tangled/fcl.ohrg.org/rheo"
BUCKET_PREFIX="tangled/fcl.ohrg.org/rheo"

version() {
  # Read it from Cargo.toml directly: cargo is not installed yet when this runs.
  awk -F'"' '/^\[workspace\.package\]/ {f=1; next} f && /^\[/ {exit} f && /^version[[:space:]]*=/ {print $2; exit}' Cargo.toml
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
    version
    return
  fi

  local v event=${TANGLED_PIPELINE_KIND:-}
  v=$(version)

  case "$event" in
    manual)
      echo build
      ;;
    push)
      if [ "${TANGLED_REF_TYPE:-}" != tag ]; then
        echo "push to ${TANGLED_REF_TYPE:-?} ${TANGLED_REF_NAME:-?}, not a tag: skip" >&2
        echo skip
        return
      fi
      if [ "${TANGLED_REF_NAME:-}" != "v$v" ]; then
        echo "tag ${TANGLED_REF_NAME:-} does not match Cargo.toml version $v" >&2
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
      echo "unsupported TANGLED_PIPELINE_KIND '$event': skip" >&2
      echo skip
      ;;
  esac
}

main "$@"
