#!/usr/bin/env bash
# One project's full measurement: re-synthesis (bench) then both tinymist
# children (drive.py). Everything is written under $WORK, never the project.
#
#   [INPUTS="k=v ..."] [BUNDLE_ON_DISK=1] run.sh <label> <project-root> <content-root> <page-rel-project> <anchor> [pkg-path] [font-path]
#
# <project-root> is a writable copy (gen.py output, or `cp -rs` of a real
# project) because the bundle main and rheo's /typ/ templates have to be
# written beside it as real files. <content-root> holds `content/` for
# RheoProject::open, which hardcodes that directory name.
set -euo pipefail
label=$1 root=$2 croot=$3 page=$4 anchor=$5 pkg=${6:-} font=${7:-}
here=$(cd "$(dirname "$0")" && pwd)
: "${WORK:?set WORK to a scratch dir}" "${BENCH:?set BENCH to the keystroke-bench binary}"
N=${N:-20}
logs=$here/logs
dump=$WORK/$label-dump
mkdir -p "$logs"
rm -rf "$dump"

crel=$page  # page relative to content/, for RheoProject
[ "$croot" = "$root" ] && crel=${page#content/}
"$BENCH" analyzer "$croot" "$crel" "$N" > "$logs/$label.analyzer.jsonl"
"$BENCH" inline "$root" "$page" "$N" "$dump" > "$logs/$label.inline.jsonl" 2> "$WORK/$label.dump.log"

# Every file tinymist reads gets a real file on disk: the bundle main, rheo's
# /typ/ templates, and synthesized auto-index pages. An overlay-only file in a
# failing compile keeps tinymist recompiling continuously (see the doc).
(cd "$dump" && find . -type f) | while read -r f; do
  [ -e "$root/$f" ] || { mkdir -p "$(dirname "$root/$f")"; cp "$dump/$f" "$root/$f"; }
done
cp "$dump/rheo_spine.typ" "$root/rheo_spine.typ"

pov=$WORK/$label-page-ov
rm -rf "$pov"; mkdir -p "$pov/$(dirname "$page")"
cp -r "$dump/typ" "$pov/"; cp "$dump/$page" "$pov/$page"

extra=()
[ -n "$pkg" ] && extra+=(--package-path "$pkg")
[ -n "$font" ] && extra+=(--font-path "$font")
for kv in ${INPUTS:-}; do extra+=(--input "$kv"); done
python3 "$here/drive.py" --root "$root" --main "$root/$page" --overlays "$pov" \
  --edit "$root/$page" --anchor "$anchor" --n "$N" --label "$label-page" \
  --log "$logs/$label.page.log" "${extra[@]}"
# BUNDLE_ON_DISK=1: write every synthesized page over <project-root> (a scratch
# copy) and open only the edited page as an overlay. Needed when the pages'
# raw text fails to compile: tinymist then ignores the other overlays.
bov=$dump
if [ -n "${BUNDLE_ON_DISK:-}" ]; then
  (cd "$dump" && find . -type f) | while read -r f; do
    [ -L "$root/$f" ] && { echo "refusing to write through symlink $root/$f"; exit 1; }
    cp "$dump/$f" "$root/$f"
  done
  bov=$pov
fi
python3 "$here/drive.py" --root "$root" --main "$root/rheo_spine.typ" --overlays "$bov" \
  --edit "$root/$page" --anchor "$anchor" --n "$N" --label "$label-bundle" \
  --log "$logs/$label.bundle.log" --export-target bundle --features bundle,html --touch-main "${extra[@]}"
