#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command=${1:-run}
if (($#)); then shift; fi
case "$command" in
  run) exec cargo run --release -- "$@" ;;
  test) exec cargo test "$@" ;;
  build) exec cargo build --release "$@" ;;
  *) echo "Unknown command: $command" >&2; exit 2 ;;
esac
