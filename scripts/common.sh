#!/bin/sh
# Shared helpers. Every script in this folder starts with:  . "$(dirname "$0")/common.sh"
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

need() {
  command -v "$1" >/dev/null 2>&1 || { echo "Missing tool: $1. $2" >&2; exit 1; }
}

need_build_tools() {
  need cargo "Install Rust from https://rustup.rs"
  need cmake "The built-in answering model needs it (macOS: brew install cmake)."
}
