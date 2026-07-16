# XVoice

Cross-platform, open-source, on-device voice intelligence SDK. Real-time
streaming speech-to-text and voice commands for Android, iOS, and the web —
**zero audio egress**: every sample is processed on the device.

Rust core engine + Silero VAD v5 + Moonshine INT8 models on ONNX Runtime,
with Kotlin (AAR), Swift (SPM), and web (wasm + onnxruntime-web) bindings,
a voice-keyboard IME, and a polished web demo console.

## Scoreboard

Produced by `harness/run_all.sh` on desktop CPU (Apple M5 Pro). Full report:
FINAL_REPORT.md.

| Metric | tiny | base | Gate | Status |
|---|---|---|---|---|
| WER (LibriSpeech subset) | 9.2% | 6.4% | ≤ 12 / 8% | PASS |
| TTFP p50 (realtime feed) | 440 ms | 422 ms | ≤ 500 ms | PASS |
| EOS → final p50 | 439 ms | 554 ms | < 700 ms | PASS |
| Peak RSS | 278 MB | 507 MB | ≤ 60 / 300 MB | FAIL¹ |
| Fuzz panics | 0 | 0 | 0 | PASS |
| Router accuracy / false intents | 100% / 0 | — | ≥ 90% / 0 | PASS |
| Web UX gates (Playwright) | 6/6 | — | all | PASS |

¹ Desktop CPU EP dequantizes INT8 to f32 at load; see BLOCKED.md MEM-1 —
device NNAPI/XNNPACK measurement is the top next step.

## Layout

| Path | Contents |
|---|---|
| `core/` | Rust engine: audio pipeline, VAD/endpointing, streaming ASR, postproc, state machine, model manager |
| `registry/` | Voice action manifest schema, validator, router, `export-tools` CLI |
| `bindings/ffi` | UniFFI surface (Kotlin/Swift) |
| `bindings/android` | Kotlin AAR + `Recorder` (VOICE_RECOGNITION) |
| `bindings/ios` | Swift package + generated binding |
| `bindings/web` | npm package: wasm module + onnxruntime-web orchestrator + AudioWorklet |
| `ime/android/` | Voice keyboard (InputMethodService, RTL-verified) |
| `demos/web/` | React demo console + Playwright UX gates |
| `demos/android/` | Demo Activity |
| `harness/` | WER / latency / memory / fuzz / router eval + scoreboard |
| `docs/` | ARCHITECTURE, API, INTEGRATION, UX, DECISIONS, SPEC |

## Build from clean clone

```
scripts/fetch_models.sh
scripts/fetch_eval_data.sh
harness/run_all.sh
```

Per-binding smoke tests and demo gates: see FINAL_REPORT.md "Reproducing".
Integration guides: docs/INTEGRATION.md.

## Progress and provenance

Built autonomously; append-only build log in PROGRESS.md, architecture
decisions in docs/DECISIONS.md, honest open items in BLOCKED.md. Dependency
licensing in LICENSES.md (MIT/Apache-2.0/BSD, one documented MPL-2.0 tooling
exception).
