#!/usr/bin/env bash
# ==============================================================================
# sheet.sh SCENE.json OUT.png [width]
#
# Renders every step of an isometric scene side by side into a high-res PNG
# using `isostudy scene-svg` and headless Chromium/Chrome. Zero GPU required.
# Environment:
#   STYLE=line   Force hairline rounded vector style
#   STYLE=solid  Force standard 4-tone solid isometric style
# ==============================================================================
set -euo pipefail

if [[ $# -lt 2 ]]; then
  echo "Usage: $0 <SCENE.json> <OUT.png> [step_width]"
  exit 1
fi

scene=$1
out=$2
w=${3:-560}
h=$((w * 10 / 17))

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
if [[ -x "$ROOT/target/release/isostudy" ]]; then
  bin="$ROOT/target/release/isostudy"
elif [[ -x "$ROOT/target/debug/isostudy" ]]; then
  bin="$ROOT/target/debug/isostudy"
else
  bin="$ROOT/target/debug/isostudy"
fi

d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT

n=$(python3 -I -c "import json,sys;print(max(1,len(json.load(open(sys.argv[1])).get('steps',[]))))" "$scene")
total_w=$((w * n))

html="<html><head><meta charset='utf-8'></head><body style='margin:0;background:#111;display:flex'>"
for i in $(seq 1 "$n"); do
  "$bin" scene-svg "$scene" ${STYLE:+--style "$STYLE"} --step "$i" --width "$w" --height "$h" -o "$d/s$i.svg" >/dev/null
  html+="$(cat "$d/s$i.svg")"
done
html+="</body></html>"
echo "$html" > "$d/p.html"

# Browser executable detection
CHROME_BIN=""
for candidate in google-chrome google-chrome-stable chromium chromium-browser; do
  if command -v "$candidate" >/dev/null; then
    CHROME_BIN="$candidate"
    break
  fi
done

if [[ -z "$CHROME_BIN" ]]; then
  echo "  [!] Neither google-chrome nor chromium found on PATH." >&2
  exit 1
fi

timeout 60 "$CHROME_BIN" --headless=new --disable-gpu --no-sandbox --hide-scrollbars \
  --window-size="${total_w},${h}" --screenshot="$out" "file://$d/p.html" >/dev/null 2>&1

if [[ -f "$out" && -s "$out" ]]; then
  printf "  \e[32m✓\e[0m Rendered %s steps (%dx%d) -> \e[1m%s\e[0m\n" "$n" "$total_w" "$h" "$out"
fi
