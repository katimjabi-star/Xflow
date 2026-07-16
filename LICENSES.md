# Dependency Licenses

All dependencies MIT, Apache-2.0, or BSD. Verified before adding.

## Models and data

| Dependency | Kind | License | Verified |
|---|---|---|---|
| Silero VAD v5 (onnx-community/silero-vad) | ONNX model | MIT | 2026-07-15 via HF API tags |
| Moonshine tiny/base (UsefulSensors/moonshine) | ONNX models + tokenizer | MIT | 2026-07-15 via HF API tags |
| LibriSpeech test-clean | eval data (never shipped) | CC BY 4.0 | 2026-07-15 openslr.org/12 |

## Rust crates

| Crate | License | Verified |
|---|---|---|
| serde, serde_json | MIT OR Apache-2.0 | 2026-07-15 |
| hound | Apache-2.0 | 2026-07-15 |
| clap | MIT OR Apache-2.0 | 2026-07-15 |
| ort (onnxruntime) | MIT OR Apache-2.0 | 2026-07-15 |
| rtrb | MIT OR Apache-2.0 | 2026-07-15 |
| rubato | MIT | 2026-07-15 |
| sha2 | MIT OR Apache-2.0 | 2026-07-15 |
| ureq | MIT OR Apache-2.0 | 2026-07-15 |
| sysinfo | MIT | 2026-07-15 |
| cpal | Apache-2.0 | 2026-07-15 |
| uniffi | MPL-2.0 (tooling + runtime, weak copyleft, file-scoped; no code copied into ours) | 2026-07-16 |
| wasm-bindgen, serde-wasm-bindgen | MIT OR Apache-2.0 | 2026-07-16 |

## JS packages

| Package | License | Verified |
|---|---|---|
| onnxruntime-web | MIT | 2026-07-16 |

## Test tooling (not shipped)

| Tool | License | Verified |
|---|---|---|
| kotlin-compiler 2.4.10 | Apache-2.0 | 2026-07-16 |
| JNA 5.17.0 | Apache-2.0 (dual LGPL) | 2026-07-16 |

## Python (harness only, not shipped)

| Package | License | Verified |
|---|---|---|
| jiwer | Apache-2.0 | 2026-07-15 |
| onnxruntime | MIT | 2026-07-15 |
| soundfile | BSD-3-Clause | 2026-07-15 |
| numpy | BSD-3-Clause | 2026-07-15 |
| requests | Apache-2.0 | 2026-07-15 |
| Parakeet TDT 0.6B v2 int8 ONNX (istupakov export) | accurate-tier ASR model | CC BY 4.0 | 2026-07-16 hf.co/istupakov/parakeet-tdt-0.6b-v2-onnx |
| Svarah (accented eval subset) | eval data (never shipped) | CC BY 4.0 | 2026-07-16 hf.co/datasets/amrithanandini/svarah |
