# Architecture Decisions

## D1. Moonshine model source (2026-07-15)
Spec names "Moonshine v2". No `moonshine-v2` repo exists on HuggingFace; the
official `UsefulSensors/moonshine` repo (MIT) is the current release line and
ships ONNX exports per tier: `onnx/merged/{tiny,base}/{float,quantized}` with
`encoder_model.onnx` + `decoder_model_merged.onnx` (KV-cache merged decoder) +
tokenizer. Using it as the Moonshine source. INT8 `quantized` is the default
per spec, `float` kept as WER-gate fallback.

## D2. Developer tooling shim workaround (2026-07-15)
Xcode 26.6 installed but license unaccepted; every /usr/bin shim (git, clang,
python3) fails until `sudo xcodebuild -license accept`. All build commands run
with `DEVELOPER_DIR=/Library/Developer/CommandLineTools`, which is fully
sufficient for macOS-host builds. iOS device/simulator builds wait on ENV-1 in
BLOCKED.md.

## D3. Harness engine protocol (2026-07-15)
The harness talks to the engine through a CLI (`core` crate binary
`xvoice-cli`) speaking JSONL events on stdout: one JSON object per event
(`ready`, `speech_start`, `partial`, `final`, `speech_end`, `error`, metrics).
Audio is fed as a WAV path plus `--realtime` flag that paces ingestion in
80 ms chunks, so TTFP/EOS-to-final are measured at the same boundary every
platform binding uses. Phase 0 ships a `--stub` mode so the harness is
end-to-end runnable before the engine exists.

## D5. Moonshine ONNX contract (probed 2026-07-15, python onnxruntime)
- Encoder: `input_values [1, num_samples]` f32 raw 16 kHz → `last_hidden_state
  [1, T, 288(tiny)]`. No mel preprocessing exists or is needed.
- Decoder (`decoder_model_merged.onnx`): `input_ids`, `encoder_hidden_states`,
  `use_cache_branch` bool, `past_key_values.{layer}.{decoder|encoder}.{key|value}`
  [1, 8, seq, 36]; outputs `logits [.., 32768]` + `present.*` mirrors. Step 0
  feeds full ids + empty (seq=0) caches + use_cache_branch=false and captures
  encoder+decoder caches; later steps feed last id only, update decoder caches,
  reuse encoder caches, use_cache_branch=true.
- Tokenizer: HF tokenizers BPE JSON, vocab 32000 + specials; `<s>`=1 is the
  decoder start token, `</s>`=2 eos; detokenize by mapping ids→tokens and
  replacing `▁` with space. Output text arrives cased and punctuated by the
  model itself.
- Measured on M5 Pro CPU (quantized tiny): 10 s clip → encode 0.02 s, 48-token
  greedy decode 0.15 s. Transcription near-perfect vs LibriSpeech reference.

## D4. Eval data (2026-07-15)
LibriSpeech test-clean (CC BY 4.0, eval only, never shipped): 25 clips 3–12 s
across ≥8 speakers, decoded FLAC→WAV (already 16 kHz mono), plus 10
silence-padded variants and 5 corrupted/empty fuzz clips generated
deterministically (seed 42) by scripts/make_eval_set.py.
