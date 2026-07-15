#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."

MOONSHINE=https://huggingface.co/UsefulSensors/moonshine/resolve/main/onnx/merged
SILERO=https://huggingface.co/onnx-community/silero-vad/resolve/main/onnx/model.onnx
DEST=models
LOCK=scripts/models.sha256

mkdir -p "$DEST/vad" "$DEST/tiny/quantized" "$DEST/tiny/float" "$DEST/base/quantized" "$DEST/base/float"

fetch() {
  local url=$1 out=$2
  if [ -f "$out" ]; then echo "have  $out"; return 0; fi
  echo "fetch $out"
  curl -sL --fail --retry 5 --retry-delay 3 --retry-all-errors -C - -o "$out.part" "$url"
  mv "$out.part" "$out"
}

fetch "$SILERO" "$DEST/vad/silero_vad.onnx"

for tier in tiny base; do
  for q in quantized float; do
    fetch "$MOONSHINE/$tier/$q/encoder_model.onnx" "$DEST/$tier/$q/encoder_model.onnx"
    fetch "$MOONSHINE/$tier/$q/decoder_model_merged.onnx" "$DEST/$tier/$q/decoder_model_merged.onnx"
  done
  fetch "https://huggingface.co/UsefulSensors/moonshine/resolve/main/ctranslate2/$tier/tokenizer.json" "$DEST/$tier/tokenizer.json"
done

if [ -f "$LOCK" ]; then
  (cd "$DEST" && shasum -a 256 -c "../$LOCK")
  echo "sha256 verification PASSED"
else
  (cd "$DEST" && find . -type f \( -name '*.onnx' -o -name '*.json' \) | sort | xargs shasum -a 256) > "$LOCK"
  echo "sha256 lockfile written to $LOCK (pin trusted on first fetch)"
fi

du -sh "$DEST"/* | sed 's/^/size /'
echo "models ready"
