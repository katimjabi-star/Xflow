#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
TOOLS_DIR="${XVOICE_SMOKE_TOOLS:-/private/tmp/claude-501/-Users-jabbir/e811f0c0-7211-4108-a93e-2a97dc6fc93e/scratchpad}"
BINARY="$TOOLS_DIR/smoke_swift"

mkdir -p "$TOOLS_DIR"

if [ ! -f "$REPO_ROOT/target/release/libxvoice_ffi.dylib" ]; then
  echo "ERROR: target/release/libxvoice_ffi.dylib not found; build the Rust FFI crate first"
  exit 1
fi

echo "compiling swift smoke test"
swiftc \
  -Xcc -fmodule-map-file="$REPO_ROOT/bindings/ios/generated/xvoice_ffiFFI.modulemap" \
  -I "$REPO_ROOT/bindings/ios/generated" \
  "$REPO_ROOT/bindings/ios/generated/xvoice_ffi.swift" \
  "$REPO_ROOT/bindings/ios/smoke/smoke.swift" \
  -L "$REPO_ROOT/target/release" -lxvoice_ffi \
  -o "$BINARY"

echo "running swift smoke test"
cd "$REPO_ROOT"
DYLD_LIBRARY_PATH="$REPO_ROOT/target/release" "$BINARY"
