#!/bin/sh
# The window app. Arguments go to the program:  scripts/run.sh --demo
. "$(dirname "$0")/common.sh"
need_build_tools
exec cargo run --locked --release -p rustyrag -- "$@"
