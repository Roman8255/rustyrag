#!/bin/sh
# Draws the pictures used in README.md (made-up documents, stand-in models). CI runs this for changes on main.
#   scripts/screenshots.sh [folder]                    default: shots/readme
#   APP=/path/to/rustyrag scripts/screenshots.sh       use a program that is already built
. "$(dirname "$0")/common.sh"
OUT="${1:-shots/readme}"
APP="${APP:-}"
if [ -z "$APP" ]; then
  need cargo "Install Rust from https://rustup.rs"
  # without llama.cpp: stand-in models are enough for pictures
  cargo build --locked --release -p rustyrag --no-default-features --features gui
  APP="${CARGO_TARGET_DIR:-$ROOT/target}/release/rustyrag"
fi
mkdir -p "$OUT"

# shot <name> [options]; the file names are the ones in docs/screenshots
shot() {
  name="$1"; shift
  "$APP" --screenshot "$OUT/$name.png" "$@"
  [ -s "$OUT/$name.png" ] || { echo "No picture for $name" >&2; exit 1; }
  echo "Saved $OUT/$name.png"
}
# demo <name> [options]: with the made-up documents
demo() { shot "$@" --demo; }

# the first start: a library of its own that nothing is ever added to
RUSTYRAG_DATA="$(cd "$OUT" && pwd)/.empty-library" shot welcome-light --light

QUERY="Aké je mesačné nájomné?"
demo search-light --page search --light
demo result-light --page search --query "$QUERY" --ask --light
demo result-dark --page search --query "$QUERY" --ask --dark
demo documents-light --page documents --light
demo models-light --page models --light
demo settings-light --page settings --light
