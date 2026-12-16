#!/usr/bin/env bash
# Regenerate the per-item sprite PNGs and verify them.
#
#   prototype-html/tools/make-item-sprites.sh
#
# Headless chromium renders tools/make-item-sprites.html (deterministic canvas
# generator over src/engine.data.js), the page emits a base64 manifest, and
# coreutils base64 -d decodes it into assets/sprites/items/<id>.png plus the
# contact sheet at /tmp/opencode/item-sprites-contact-sheet.png. The verifier
# page then re-checks the PNGs on disk (16×16, opaque band, declared palette,
# pairwise distinctness). Re-running is safe and idempotent: the catalog in
# src/engine.data.js is the single source of truth.
set -euo pipefail

cd "$(dirname "$0")/.."

CHROMIUM="${CHROMIUM:-/etc/profiles/per-user/craig/bin/chromium}"
ITEMS_DIR="assets/sprites/items"
SHEET_PATH="${SHEET_PATH:-/tmp/opencode/item-sprites-contact-sheet.png}"

run_page() {
  "$CHROMIUM" --headless=new --no-sandbox --disable-gpu --disable-dev-shm-usage \
    --allow-file-access-from-files --dump-dom "file://$PWD/$1"
}

title_of() { grep -o '<title>[^<]*' "$1" | head -1 | sed 's/<title>//'; }

# ---- 1. generate the manifest ------------------------------------------------

GEN_DOM="$(mktemp)"
VERIFY_DOM="$(mktemp)"
trap 'rm -f "$GEN_DOM" "$GEN_DOM.manifest" "$VERIFY_DOM"' EXIT
run_page tools/make-item-sprites.html > "$GEN_DOM"

GEN_TITLE="$(title_of "$GEN_DOM")"
echo "generator: $GEN_TITLE"
case "$GEN_TITLE" in
  *FAIL*) echo "generator self-check failed; refusing to write sprites" >&2; exit 1 ;;
esac

awk '/^===SPRITE-MANIFEST-BEGIN===$/{found=1; next} /^===SPRITE-MANIFEST-END===$/{found=0} found' \
  "$GEN_DOM" > "$GEN_DOM.manifest"

# ---- 2. decode sprites + contact sheet ---------------------------------------

mkdir -p "$ITEMS_DIR" "$(dirname "$SHEET_PATH")"
count=0
while IFS=$'\t' read -r key b64; do
  [ -n "$key" ] || continue
  if [ "$key" = "sheet" ]; then
    printf '%s' "$b64" | tr -d '\n' | base64 -d > "$SHEET_PATH"
    echo "wrote $SHEET_PATH"
  else
    printf '%s' "$b64" | tr -d '\n' | base64 -d > "$ITEMS_DIR/$key.png"
    count=$((count + 1))
  fi
done < "$GEN_DOM.manifest"
echo "wrote $count sprites to $ITEMS_DIR/"

# ---- 3. verify the PNGs on disk ------------------------------------------------

run_page tools/verify-item-sprites.html > "$VERIFY_DOM"

VERIFY_TITLE="$(title_of "$VERIFY_DOM")"
echo "verifier: $VERIFY_TITLE"
case "$VERIFY_TITLE" in
  *FAIL*)
    echo "--- verifier report ---" >&2
    awk '/<pre id="results">/,/<\/pre>/' "$VERIFY_DOM" >&2
    exit 1
    ;;
esac