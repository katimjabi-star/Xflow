#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export DEVELOPER_DIR="${DEVELOPER_DIR:-/Library/Developer/CommandLineTools}"
export PATH="$HOME/.cargo/bin:$HOME/.local/bin:$PATH"

STUB="${STUB:-0}"
FLAGS=()
[ "$STUB" = "1" ] && FLAGS+=(--stub)
[ "${STRICT:-0}" = "1" ] && FLAGS+=(--strict)

echo "== build"
cargo build --release --workspace
echo "== unit tests"
cargo test --release --workspace
echo "== fmt + clippy"
cargo fmt --check
cargo clippy --release --workspace -- -D warnings
echo "== scoreboard"
cd harness && ../.venv/bin/python scoreboard.py ${FLAGS[@]+"${FLAGS[@]}"}
