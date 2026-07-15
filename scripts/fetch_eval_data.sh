#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

CACHE=harness/data/cache
TARBALL=$CACHE/test-clean.tar.gz
URL=https://www.openslr.org/resources/12/test-clean.tar.gz

mkdir -p "$CACHE"
if [ ! -f "$TARBALL" ]; then
  echo "fetch LibriSpeech test-clean (~346 MB)"
  curl -sL --fail --retry 3 -C - -o "$TARBALL.part" "$URL"
  mv "$TARBALL.part" "$TARBALL"
fi
if [ ! -d "$CACHE/LibriSpeech" ]; then
  tar -xzf "$TARBALL" -C "$CACHE"
fi
.venv/bin/python scripts/make_eval_set.py
echo "eval data ready"
