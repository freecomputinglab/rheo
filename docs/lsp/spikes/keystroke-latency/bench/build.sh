#!/usr/bin/env bash
# Pins the bench to the workspace's own lockfile, builds release into a
# target dir outside the repo. Usage: ./build.sh <target-dir>
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
cp "$here/../../../../../Cargo.lock" "$here/Cargo.lock"
CARGO_TARGET_DIR="$1" cargo build --release --manifest-path "$here/Cargo.toml"
rm -f "$here/Cargo.lock"
