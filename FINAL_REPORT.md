# XVoice — Final Build Report

Autonomous overnight build, 2026-07-15 → 2026-07-16, on an Apple M5 Pro
(15 cores, 48 GB). Full log in PROGRESS.md; decisions in docs/DECISIONS.md;
open items in BLOCKED.md.

## What was built

A working, tested, documented cross-platform on-device voice intelligence SDK:

- **Rust core engine** (`core/`): 16 kHz f32 audio pipeline (lock-free SPSC
  ring, rubato resampling, 240 ms pre-roll), Silero VAD v5 endpointing,
  Moonshine INT8 streaming ASR with KV-cache greedy decode and
  stable/volatile partials every 320 ms, five-stage text post-processing
  (fillers, spoken punctuation, rule-based ITN, capitalization, custom
  vocabulary with Damerau-Levenshtein correction), typed-error state machine,
  model manager (sha256, resumable downloads, RAM-based tier selection).
- **Voice action registry + router** (`registry/`): manifest schema,
  validator with precise error paths, normalization + template matcher,
  Command/Auto modes, `export-tools` CLI emitting LLM tool-call JSON schema.
- **Bindings**: Kotlin AAR (UniFFI + JNA, plus `Recorder` using
  VOICE_RECOGNITION), Swift package (UniFFI), web npm package (hybrid: 316 KB
  wasm module for shared logic + onnxruntime-web sessions + AudioWorklet
  capture), and a JSONL-event CLI used by the harness. All three bindings
  smoke-tested transcribing the same WAV **byte-identically to core**.
- **Web demo** (`demos/web/`): polished React console (amber broadcast-
  instrument design), live waveform, VU-ring mic FAB, stable/volatile
  transcript, intent drawer, settings panel, live TTFP/EOS-final stats
  footer, permission explainer, model download card, recovery UI for all 7
  error codes, keyboard + screen-reader accessible.
- **Android** (`demos/android/`, `ime/android/`): demo Activity with
  explainer sheet + error recovery cards; voice-keyboard IME with waveform
  strip, stable/volatile composing preview (setComposingText/commitText), RTL
  verified with Arabic (JVM tests). Compile-verified: AAR + 2 APKs build.
- **Verification harness** (`harness/`): 25 LibriSpeech clips + 10
  silence-padded + 5 fuzz, WER (jiwer), real-time-paced TTFP / EOS-to-final
  p50/p95, RSS peak, router corpus (50 commands + 20 dictation), single
  scoreboard with gates; Playwright UX gates against the real demo with a
  fake-mic fixture.

## Scoreboard (final run, desktop CPU, both tiers)

| Metric | Value | Gate | Status |
|---|---|---|---|
| WER tiny | 9.2% | ≤ 12% | PASS |
| WER base | 6.4% | ≤ 8% | PASS |
| TTFP p50 tiny (realtime) | 439.9 ms (p95 776.8) | ≤ 500 ms | PASS |
| TTFP p50 base (realtime) | 422.2 ms (p95 1185.0) | ≤ 500 ms | PASS |
| EOS→final p50 tiny | 439.3 ms (p95 551.2) | < 700 ms | PASS |
| EOS→final p50 base | 553.9 ms (p95 706.0) | < 700 ms | PASS |
| Peak RSS tiny | 277.6 MB | ≤ 60 MB | FAIL (MEM-1) |
| Peak RSS base | 507.4 MB | ≤ 300 MB | FAIL (MEM-1) |
| Fuzz failures | 0 of 5 | 0 | PASS |
| Router accuracy | 100% (50/50) | ≥ 90% | PASS |
| Router false intents | 0 of 20 | 0 | PASS |

**GATES: 7/9 PASS** (both misses are the documented desktop-CPU memory
limitation, MEM-1).

Playwright UX gates: **6/6 PASS** (explainer-once, listening affordance
< 100 ms, partial < 500 ms of onset with CLS < 0.02, final + live stats,
all 7 error recovery UIs, keyboard operability). In-browser measured TTFP
26–36 ms wall, EOS→final ≈ 200 ms with threaded WASM.

Unit tests: 44 core (postproc/VAD/model-manager/engine e2e/stub/ASR smoke),
37 registry, 3 Android JVM (RTL). Binding smokes: Kotlin PASS, Swift PASS,
web PASS.

## Blocked / known-limit items (full detail in BLOCKED.md)

| Item | Root cause | Proposed fix |
|---|---|---|
| MEM-1: 60/300 MB ceilings fail on desktop (tiny ~286 MB, base ~508 MB) | ORT CPU EP dequantizes QDQ INT8 to f32 at load; merged If-node duplicates weights | Requantize as QOperator/MatMulNBits; split merged decoder; measure NNAPI/XNNPACK on device (expected to hold) |
| T3-BEAM: finalization is greedy, not beam-4 | merged KV-cache export exposes no per-beam cache duplication | re-export separate cached/uncached decoders and implement beam with per-beam KV |
| ENV-1: Xcode license unaccepted on build host | needs `sudo xcodebuild -license accept` | run once; CLT toolchain proved sufficient for everything shipped |
| T7-SIG: manifest signature verification stubbed (by spec) | reserved field only | ed25519 detached signature over canonical JSON |
| iOS xcframework not cross-compiled | out of overnight scope | `cargo build --target aarch64-apple-ios` + xcframework packaging (Android arm64 `.so` IS built and verified live on a Galaxy S25) |

## Prioritized next steps

1. **On-device NPU/DSP benchmarking**: the arm64 engine already runs live
   on a Galaxy S25 (real-time transcription verified); next, wire
   NNAPI→XNNPACK→CPU and CoreML→CPU EP chains (config plumbing exists) and
   capture formal WER/TTFP/RSS numbers on hardware — closes MEM-1.
2. **Memory: QOperator requantization** of Moonshine exports so packed INT8
   executes natively on desktop CPU too.
3. **Manifest signing** (T7-SIG) with a key registry.
4. **Model-based punctuation/cleanup** pass behind the existing
   `PostProcessor` hook.
5. **Arabic ASR tier evaluation**: Moonshine tiny-ar exists upstream; the
   IME already renders RTL.
6. **Beam-4 finalization** (T3-BEAM).

## Reproducing from a clean clone

```
scripts/fetch_models.sh          # ~450 MB, sha256-pinned
scripts/fetch_eval_data.sh       # LibriSpeech test-clean subset (eval only)
harness/run_all.sh               # build + tests + full scoreboard
(cd bindings/web && npm i && npm run smoke)
(cd demos/web && npm i && npx playwright install chromium && npx playwright test)
(cd demos/android && ./gradlew assembleDebug test)
bash bindings/android/smoke/run_smoke.sh
bash bindings/ios/smoke/run_smoke.sh
```

Requirements: Rust stable + wasm32 target + wasm-bindgen-cli, Python 3.12
(uv), Node 20+, JDK 17 + Android SDK 36 (Android parts), macOS CLT (Swift).
