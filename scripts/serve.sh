#!/bin/sh
# The library as a web page on http://127.0.0.1:4280 (stop with Ctrl+C).
# Other computers: set RUSTYRAG_PASSWORD and add --listen 0.0.0.0:4280
. "$(dirname "$0")/common.sh"
need_build_tools
exec cargo run --locked --release -p rustyrag -- --serve "$@"
