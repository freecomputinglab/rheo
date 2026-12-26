#!/usr/bin/env bash
# Pins and fetches the tinymist that release builds bundle into rheo
# (`--features rheo/bundled-tinymist`, see crates/cli/build.rs).
#
# Usage:
#   tinymist.sh version                  print the pinned tinymist version
#   tinymist.sh fetch <target> <dir> [<dl-dir>]
#                                        download, verify and extract tinymist for
#                                        <target> into <dir>; print the executable's path.
#                                        An archive already in <dl-dir> (or $TINYMIST_DL_DIR)
#                                        is reused when its sha256 still matches the pin;
#                                        otherwise it is downloaded there. Default: a temp dir.
#
# To bump: change VERSION and every digest below together, taking the digests
# from the `sha256.sum` asset of the upstream release. The digests are pinned
# here on purpose: a sha256.sum downloaded at run time would vouch for itself.
# Works under the bash GitHub's runners provide on Linux, macOS and Windows.
set -euo pipefail

VERSION="0.15.14"

# <target> <sha256 of the upstream archive>
DIGESTS="
x86_64-unknown-linux-gnu 579f2c647097190906b0bc2a4b6b118331bf461addcb644676fc1d6e0571f7c6
aarch64-unknown-linux-gnu c08dae2d3eb82259e110024083a45e56e8535abe02603ad5414a30b0acb4f597
x86_64-apple-darwin d95aa2621b6b4f5493a22cbfa901a4d3cc1ca225d80e511fe263fa184f57e68d
aarch64-apple-darwin 2fb28a4d3e31e0e5502cb9243561a94f594bfbd6a3caeed0ead71d2fbbc41669
x86_64-pc-windows-msvc be57e4a5776ebebc231e9562f67454bf65f77633f5c29951e9c4dba9a83a99d1
aarch64-pc-windows-msvc eea7e49a9f1fbfd2026b4da87a097e9d605afa49adf68b694553e15a92f87c41
"

BASE_URL="https://github.com/Myriad-Dreamin/tinymist/releases/download/v$VERSION"

# Hashes stdin: given a path containing `\` (every Windows path), sha256sum
# escapes the filename and prefixes the digest with `\`.
sha256_of() { # <file>
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum <"$1" | cut -d' ' -f1
  else
    shasum -a 256 <"$1" | cut -d' ' -f1
  fi
}

extract_zip() { # <zip> <dir>
  if command -v unzip >/dev/null 2>&1; then
    unzip -q -o "$1" -d "$2"
  elif command -v 7z >/dev/null 2>&1; then
    7z x -y "-o$2" "$1" >/dev/null
  else
    powershell.exe -NoProfile -Command \
      "Expand-Archive -Force -LiteralPath '$(cygpath -w "$1")' -DestinationPath '$(cygpath -w "$2")'"
  fi
}

fetch() { # <target> <dest-dir> [<dl-dir>]
  local target=${1:?usage: tinymist.sh fetch <target> <dest-dir> [<dl-dir>]}
  local dest=${2:?usage: tinymist.sh fetch <target> <dest-dir> [<dl-dir>]}
  local dl=${3:-${TINYMIST_DL_DIR:-}}
  local want ext exe tool
  want=$(printf '%s\n' "$DIGESTS" | awk -v t="$target" '$1 == t {print $2}')
  if [ -z "$want" ]; then
    echo "no pinned tinymist digest for target $target" >&2
    exit 1
  fi
  case "$target" in
    *windows*) ext=zip exe=tinymist.exe ;;
    *) ext=tar.gz exe=tinymist ;;
  esac

  mkdir -p "$dest"
  local work
  work=$(mktemp -d)
  trap "rm -rf '$work'" EXIT
  local archive="$work/tinymist-$target.$ext"
  local got
  if [ -n "$dl" ]; then
    mkdir -p "$dl"
    archive="$dl/tinymist-$target.$ext"
    # A cached archive is only reused when it still matches the pin.
    if [ -f "$archive" ] && [ "$(sha256_of "$archive")" != "$want" ]; then
      echo "cached tinymist-$target.$ext does not match the pinned digest; downloading again" >&2
      rm -f "$archive"
    fi
  fi
  if [ ! -f "$archive" ]; then
    curl -fsSL -o "$archive.part" "$BASE_URL/tinymist-$target.$ext"
    mv "$archive.part" "$archive"
  fi

  got=$(sha256_of "$archive")
  if [ "$got" != "$want" ]; then
    [ -z "$dl" ] || rm -f "$archive"
    echo "tinymist-$target.$ext digest mismatch: pinned $want, got $got" >&2
    exit 1
  fi

  mkdir "$work/x"
  if [ "$ext" = zip ]; then
    extract_zip "$archive" "$work/x"
    tool="$work/x/$exe"
  else
    tar -xzf "$archive" -C "$work/x"
    tool="$work/x/tinymist-$target/$exe"
  fi
  if [ ! -f "$tool" ]; then
    echo "$exe not found in tinymist-$target.$ext" >&2
    exit 1
  fi
  cp "$tool" "$dest/$exe"
  chmod +x "$dest/$exe"
  echo "$dest/$exe"
}

case "${1:-}" in
  version) echo "$VERSION" ;;
  fetch) shift; fetch "$@" ;;
  *) echo "usage: tinymist.sh version | fetch <target> <dest-dir> [<dl-dir>]" >&2; exit 2 ;;
esac
