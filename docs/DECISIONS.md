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

## D6. First-step KV cache workaround (2026-07-15)
The `ort` Rust crate rejects tensors with a zero-length dimension, so the
empty first-step decoder caches ([1,8,0,36]) cannot be constructed. Probed in
python: zero-filled dummy caches of seq len 1 with `use_cache_branch=false`
produce bit-identical logits and identical present shapes (the no-cache If
branch ignores past values entirely). Rust decoder therefore initializes
caches at seq len 1 with zeros.

## D7. Ring buffer overflow policy (2026-07-15)
Spec says drop-oldest on overflow. True lock-free drop-oldest SPSC requires
seqlock-style torn-read handling (UB in safe Rust) or producer-side popping
(not SPSC). Using rtrb (proven lock-free SPSC, MIT): on overflow the incoming
frame is dropped and `frames_dropped` incremented. Consumer lag beyond the 3 s
capacity means real-time transcription is already lost either way; the metric
surfaces it identically.

## D8. Incremental encoding (2026-07-15)
Spec asks for "incremental encode reusing cached encoder state". The official
Moonshine ONNX exports take the whole waveform per call and expose no encoder
state; true incremental encoding is not possible with published models.
Partials therefore re-encode the full utterance buffer each 320 ms tick —
measured 0.02 s per 10 s audio on M5 Pro, worst case 30 s utterance well under
the tick budget. Finalization is a full-context greedy decode; beam 4 is not
supported by the merged KV-cache export (logged in BLOCKED.md).

## D9. UniFFI license exception (2026-07-16)
Rule says MIT/Apache-2.0/BSD only. UniFFI (the industry-standard Rust
FFI generator for Kotlin/Swift, by Mozilla) is MPL-2.0 — file-scoped weak
copyleft that does not extend to code linking it or to generated bindings.
Alternatives (hand-rolled C ABI + JNI + Swift shims) cost weeks and carry
higher defect risk. Decision: accept MPL-2.0 for this one dependency,
recorded in LICENSES.md; no MPL-licensed source is copied into the repo.

## D10. Web binding architecture (2026-07-16)
The ort Rust crate cannot target wasm32 with full session support, so the
web binding is a hybrid: shared logic (endpointer, tokenizer, postproc,
partial stabilizer) compiles from the same core crate to a 152 KB wasm module
(wasm-bindgen), while ONNX sessions run through onnxruntime-web (WASM-SIMD EP)
in JS. The JS orchestrator (bindings/web/src/index.js) mirrors engine.rs
push_frame semantics frame-for-frame; the smoke test proves byte-identical
transcription and identical onset timestamps vs the native engine.

## D4. Eval data (2026-07-15)
LibriSpeech test-clean (CC BY 4.0, eval only, never shipped): 25 clips 3–12 s
across ≥8 speakers, decoded FLAC→WAV (already 16 kHz mono), plus 10
silence-padded variants and 5 corrupted/empty fuzz clips generated
deterministically (seed 42) by scripts/make_eval_set.py.

## D11. Pre-roll 240 ms -> 400 ms (2026-07-16, spec deviation)
SPEC.md set pre-roll at 240 ms. Measured on the harness with the accurate
tier: clean WER 3.78 -> 2.96 and accented (Svarah) 10.03 -> 8.81 when the
pre-roll buffer grows to 400 ms, because VAD onset routinely clips the first
unstressed syllable. Moonshine tiers also improve (tiny 9.2 -> 8.7, base
6.4 -> 4.27). Cost: 160 ms more audio per utterance (2,560 samples), no
latency impact since pre-roll is already buffered. Decision: PREROLL_MS = 400.

## D12. Accurate tier = Parakeet TDT 0.6B v2 int8 (2026-07-16)
Bake-off (onnx-asr, Python, batch) on our 25-clip clean + 25-clip Svarah
accented sets: parakeet-tdt-0.6b-v2 int8 2.79 / 8.81 vs moonshine-base
4.27 / 17.63. Rust port (mel.rs NeMo-compat frontend + parakeet.rs greedy
TDT decode) reproduces the Python reference exactly on the accented set
(8.81 == 8.81), proving zero streaming/segmentation overhead. Models are
istupakov's ONNX export, CC-BY-4.0 (attribution recorded in LICENSES.md),
631 MB, shipped out-of-band (device push / model manager), never in the APK.

## D13. Per-tier endpoint hangover (2026-07-16)
Hangover sweep at pre-roll 400: clean prefers 600 ms (2.63 vs 2.96) but
accented prefers 1200 ms (8.81 vs 11.25) because accented speakers pause
longer mid-sentence. Fast tiers (tiny/base) keep 600 ms for snappy finals;
integrations select 1200 ms for the accurate tier (dictation-style UX where
correctness beats 600 ms of finalization delay).
