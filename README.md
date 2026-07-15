# XVoice

Cross-platform, open-source, on-device voice intelligence SDK. Real-time
speech-to-text and voice commands for Android, iOS, web, and first-party
Android OS integrations. Zero audio egress: everything runs on the device.

Rust core engine + Silero VAD + Moonshine ONNX models via ONNX Runtime, with
Kotlin (AAR), Swift (SPM), and wasm (npm) bindings.

## Layout

| Path | Contents |
|---|---|
| `core/` | Rust engine: audio pipeline, VAD, streaming ASR, post-processing, state machine |
| `bindings/` | Kotlin AAR, Swift Package, wasm npm package |
| `ime/android/` | Voice keyboard (InputMethodService) |
| `registry/` | Voice action manifest schema, validator, router, export-tools CLI |
| `harness/` | WER / latency / memory / router eval suite |
| `demos/` | React web demo, Android demo Activity |
| `docs/` | SPEC, ARCHITECTURE, API, INTEGRATION, UX, DECISIONS |

## Build

```
scripts/fetch_models.sh
harness/run_all.sh
```

Scoreboard is produced by `harness/run_all.sh`. See PROGRESS.md for build log.
