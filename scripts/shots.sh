#!/usr/bin/env bash
# Regenerate all Gizlet Store art (512x512 icon, 1920x1080 cover, and 1024x768 4:3 screenshots)
# directly from the SnowRush engine.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release --locked
bin=./target/release/snowrush
mkdir -p store

GIZLET_LANG=en SNOWRUSH_WINDOW=512x512 SNOWRUSH_SCENE=icon SNOWRUSH_CAPTURE=store/icon.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1920x1080 SNOWRUSH_SCENE=cover SNOWRUSH_CAPTURE=store/cover.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1024x768 SNOWRUSH_SCENE=play_skis SNOWRUSH_CAPTURE=store/play_skis.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1024x768 SNOWRUSH_SCENE=sunset SNOWRUSH_CAPTURE=store/sunset_board.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1024x768 SNOWRUSH_SCENE=aurora SNOWRUSH_CAPTURE=store/aurora.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1024x768 SNOWRUSH_SCENE=avalanche SNOWRUSH_CAPTURE=store/avalanche.png "$bin"
GIZLET_LANG=en SNOWRUSH_WINDOW=1024x768 SNOWRUSH_SCENE=title_skis SNOWRUSH_CAPTURE=store/title.png "$bin"

# Normalize Retina 2x captures to crisp target Store dimensions on macOS
if command -v sips >/dev/null 2>&1; then
  sips -z 512 512 store/icon.png >/dev/null
  sips -z 1080 1920 store/cover.png >/dev/null
  for f in store/play_skis.png store/sunset_board.png store/aurora.png store/avalanche.png store/title.png; do
    sips -z 768 1024 "$f" >/dev/null
  done
fi
echo "Generated Store art in store/"
