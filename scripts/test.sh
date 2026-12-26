#!/bin/sh
# All tests and clippy, for the window build and the server-only build. No model is downloaded.
. "$(dirname "$0")/common.sh"
need_build_tools
cargo test --locked --workspace
cargo test --locked -p rustyrag --no-default-features
cargo clippy --locked --workspace --all-targets
cargo clippy --locked -p rustyrag --no-default-features --all-targets
