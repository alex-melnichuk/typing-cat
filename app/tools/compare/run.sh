#!/bin/bash
# Compares the native cat (src/cat) with cat-engine.js: same scenarios -> PNG -> per-pixel diff.
# Requires: a built target/release/murchyk, google-chrome, python3 with Pillow and numpy.
# ./run.sh [scenarios...]  -> results in /tmp/murchyk-compare (rs/, js/, diff/)
set -e
SRC=$(cd "$(dirname "$0")" && pwd); APP=$(cd "$SRC/../.." && pwd)
D=${OUT:-/tmp/murchyk-compare}; rm -rf "$D"; mkdir -p "$D/rs" "$D/js"; cd "$D"
cp "$SRC/harness.html" "$SRC/diff.py" . && cp "$APP/ui/vendor/three.min.js" "$APP/ui/cat-engine.js" "$APP/ui/phones-data.js" .
python3 "$SRC/gen.py" >/dev/null
BIN="$APP/src-tauri/target/release/murchyk"
for s in ${@:-idle coats typing mouse sleep pet outline lick look music phones cable}; do
  "$BIN" --cat-snapshot $s.json rs >/dev/null
  echo "window.SCRIPT = $(cat $s.json);" > script.js
  for shot in $(python3 -c "import json;print(' '.join(x['shot'] for x in json.load(open('$s.json'))['steps'] if 'shot' in x))"); do
    timeout 60 google-chrome --headless=new --use-angle=swiftshader --enable-unsafe-swiftshader --window-size=300,312 \
      --force-device-scale-factor=1 --hide-scrollbars --screenshot="$D/js/$shot.png" "file://$D/harness.html?shot=$shot" >/dev/null 2>&1
  done
done
python3 diff.py
echo "Snapshots: $D/diff (left: website, middle: native, right: difference)"
