#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
TOOLS_DIR="${XVOICE_SMOKE_TOOLS:-/private/tmp/claude-501/-Users-jabbir/e811f0c0-7211-4108-a93e-2a97dc6fc93e/scratchpad}"
KOTLIN_VERSION=2.4.10
JNA_VERSION=5.17.0
KOTLINC="$TOOLS_DIR/kotlinc/bin/kotlinc"
JNA_JAR="$TOOLS_DIR/jna-$JNA_VERSION.jar"
SMOKE_JAR="$TOOLS_DIR/smoke.jar"

mkdir -p "$TOOLS_DIR"

if [ ! -f "$REPO_ROOT/target/release/libxvoice_ffi.dylib" ]; then
  echo "ERROR: target/release/libxvoice_ffi.dylib not found; build the Rust FFI crate first"
  exit 1
fi

if [ ! -x "$KOTLINC" ]; then
  echo "downloading kotlin-compiler $KOTLIN_VERSION"
  curl -sL -o "$TOOLS_DIR/kotlin-compiler-$KOTLIN_VERSION.zip" "https://github.com/JetBrains/kotlin/releases/download/v$KOTLIN_VERSION/kotlin-compiler-$KOTLIN_VERSION.zip"
  unzip -q -o "$TOOLS_DIR/kotlin-compiler-$KOTLIN_VERSION.zip" -d "$TOOLS_DIR"
fi

if [ ! -f "$JNA_JAR" ]; then
  echo "downloading jna $JNA_VERSION"
  curl -sL -o "$JNA_JAR" "https://repo1.maven.org/maven2/net/java/dev/jna/jna/$JNA_VERSION/jna-$JNA_VERSION.jar"
fi

echo "compiling smoke test"
"$KOTLINC" \
  "$REPO_ROOT/bindings/android/generated/uniffi/xvoice_ffi/xvoice_ffi.kt" \
  "$REPO_ROOT/bindings/android/smoke/SmokeTest.kt" \
  -classpath "$JNA_JAR" -include-runtime -d "$SMOKE_JAR"

echo "running smoke test"
cd "$REPO_ROOT"
java -Djna.library.path="$REPO_ROOT/target/release" -cp "$SMOKE_JAR:$JNA_JAR" SmokeTestKt
