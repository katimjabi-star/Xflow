# XVoice — Full Product & Technical Specification

Cross-platform, open-source, on-device voice intelligence SDK. One reusable
dependency giving any company app (native Android, iOS, React web, first-party
Android OS) real-time on-device speech-to-text and voice commands.

Stack: Silero VAD ONNX (~2 MB, MIT) + Moonshine v2 Tiny/Base ONNX streaming (MIT)
+ ONNX Runtime (NNAPI/CoreML/WASM EPs).
Targets: first partial < 350 ms perceived, final transcript < 700 ms after end of
speech, memory ≤ 60 MB (Tiny) / 300 MB (Base), zero audio egress.

## T1. Audio Pipeline

- Canonical format: 16 kHz, mono, f32 PCM, frames of 1280 samples (80 ms).
- Capture abstraction: Rust trait `AudioSource` with `start()`, `stop()`,
  `frames() -> Receiver<Frame>`; implementations: file source (harness), cpal
  desktop source, JS AudioWorklet source (web), platform callback source
  (Android/iOS push frames through bindings).
- Resample any input rate to 16 kHz with rubato (sinc, quality medium). Downmix
  stereo by averaging.
- Lock-free SPSC ring buffer (3 s capacity) between capture and processing
  threads. On overflow drop oldest and increment `frames_dropped` metric.
- Pre-roll buffer: retain last 240 ms of audio before VAD speech onset and
  prepend to the utterance so first phonemes are never clipped.
- Request platform AEC/AGC/NS where available: Android `VOICE_RECOGNITION` audio
  source, iOS `voiceProcessing` AVAudioEngine mode, browser `getUserMedia`
  constraints `echoCancellation, noiseSuppression, autoGainControl: true`.

## T2. VAD and Endpointing

- Silero VAD v5 ONNX, 512-sample windows, maintain h/c state across calls, reset
  on session stop.
- Speech onset: probability > 0.5 for 3 consecutive windows. Speech offset
  (endpoint): probability < 0.35 sustained for `hangover_ms` (default 600,
  configurable 300–1200).
- Min utterance 250 ms (discard shorter), max utterance 30 s (force-finalize and
  continue).
- Emit `SpeechStart`, `SpeechEnd(reason)` events; both surface to the UX layer
  for visual state.

## T3. Streaming ASR

- Moonshine v2 streaming: append incoming frames to utterance buffer, run
  incremental encode reusing cached encoder state, greedy decode for partials.
- Partial cadence: every 320 ms of new speech audio, emit current hypothesis.
- Partial stabilization: mark tokens stable once unchanged across 2 consecutive
  partials; expose `(stable_prefix, volatile_suffix)` in `onPartial` so UIs can
  render committed vs in-flight text differently.
- Finalization on endpoint: one full-context decode of the complete utterance
  (beam width 4 if the export supports it, else greedy), then postprocess, then
  `onFinal`.
- ORT session: `intra_op_num_threads = physical_cores.min(4)`, graph
  optimization ALL, arena allocator on; load INT8-quantized models by default
  with f32 fallback if WER gate fails; EP order Android NNAPI→XNNPACK→CPU,
  iOS CoreML→CPU, web WASM-SIMD (threads if crossOriginIsolated).

## T4. Post-Processing

- Pipeline stages, each toggleable in config: filler removal (um/uh/like-as-
  filler via token rules), spoken punctuation commands ("comma", "new line",
  "question mark"), inverse text normalization for numbers/dates/times/currency
  (rule-based), capitalization (sentence-initial + custom vocab casing), custom
  vocabulary biasing (user list boosts decode and corrects near-miss tokens by
  edit distance ≤ 2).
- Hook interface `PostProcessor` so a future model-based cleanup pass can be
  inserted without API change.

## T5. Engine State Machine and API

- States: `Idle → Initializing → Ready → Listening → Processing → Ready`, plus
  `Error(recoverable: bool)`. Illegal transitions return typed errors, never
  panic.
- Core API (UniFFI-exposed): `XVoice.create(config)`, `startListening(mode:
  Dictation|Command|Auto)`, `stopListening()`, `pushFrame(frame)` (binding-side
  capture), `registerManifest(json)`, `setCustomVocabulary(list)`, `destroy()`.
- Events: `onStateChange(state)`, `onSpeechStart()`, `onAudioLevel(rms_db)` at
  10 Hz for waveform UI, `onPartial(stable, volatile)`, `onFinal(text,
  confidence, duration_ms)`, `onIntent(action, slots, confidence)`,
  `onError(code, message, recoverable)`.
- Error codes enum: `ModelMissing, ModelCorrupt, AudioPermissionDenied,
  AudioDeviceLost, InferenceFailure, ManifestInvalid, OutOfMemory`.
- Threading: capture thread (real-time, no allocation in hot path) → ring buffer
  → inference thread → event dispatch on a dedicated callback thread; bindings
  marshal to main/UI thread.

## T6. Model Manager

- `models.json` registry: model id, version, url, sha256, size, tier. Download
  to app-private storage, verify sha256, atomic rename; resume partial
  downloads.
- Tier selection at init: total RAM < 3 GB or no NNAPI → Tiny; else Base.
  Overridable in config.
- First-run flow returns `ModelMissing` with a download handle exposing progress
  (for UX progress bar) rather than blocking init.

## T7. Voice Action Registry and Router

- Manifest JSON: `app_id`, `version`, `actions[]` with `name`, `description`,
  `slots[]` (name, type: string|number|contact|location|datetime, required),
  `examples[]` (≥ 3 each, slot placeholders in braces), `intent_uri`.
- Validator with precise error paths. Signed-manifest field reserved
  (`signature`, verification stubbed with TODO in BLOCKED.md).
- Matching: normalize (lowercase, strip punctuation, number words→digits) →
  template match against examples with slot wildcards → score = token overlap ×
  slot fill completeness; threshold 0.7 dispatches `onIntent`, below threshold
  in Command mode returns `onFinal` with `no_match` flag. Auto mode: command
  grammar tried first, falls back to dictation.
- The schema must be directly convertible to LLM tool-call JSON schema; provide
  `registry export-tools` CLI proving it.

## U1. Interaction States and Feedback

Every surface implements this exact state-feedback mapping:

- `Ready`: idle mic icon.
- `Listening, silence`: mic icon pulses gently; subtle "listening" affordance
  within 100 ms of tap so the user never doubts the tap registered.
- `Listening, speech`: live waveform/level meter driven by `onAudioLevel`;
  partial text renders immediately — stable prefix in full-opacity text,
  volatile suffix in 50% opacity, updating in place with no flicker
  (diff-render, never re-mount).
- `Processing` (endpoint hit, finalizing): waveform collapses to a 3-dot
  shimmer; must resolve < 700 ms.
- `onFinal`: volatile text snaps to full opacity with a 120 ms ease; optional
  soft completion tick sound (default off) and light haptic on mobile.
- `Error`: never dead-end. Each error code maps to a human message and one
  recovery action (e.g. PermissionDenied → "Microphone access is off" + button
  to system settings; ModelMissing → inline download card with progress and
  size).
- Command mode: recognized intent shows a confirmation chip ("Navigating to
  Marina Mall") with 2 s undo before dispatch for destructive/irreversible
  actions; non-destructive actions dispatch instantly with a toast.

## U2. Latency Masking Rules

- Show the listening state transition instantly on tap; never wait for engine
  `Ready` roundtrip.
- Always render partials; never buffer text until final. Perceived speed comes
  from partials, enforce this in demo code review.
- If finalization exceeds 700 ms, keep last partial visible rather than
  clearing to a spinner.

## U3. Permission and Onboarding Flow

- Pre-permission explainer sheet (why mic, on-device privacy claim, "audio never
  leaves your device") shown once before the OS permission dialog; denial path
  shows recovery UI, not a crash or silent fail.
- First-run model download: card with size, progress bar, cancel; dictation
  button disabled with tooltip until ready.

## U4. Web Demo App (React) — polished, not a test page

- Layout: centered transcript canvas, floating mic FAB bottom-center, command
  console drawer on the right showing routed intents as cards (action name,
  slots table, confidence bar).
- Follow the frontend-design skill; distinctive type pairing, dark theme
  default, CSS custom properties as design tokens, waveform as canvas-rendered
  bars from `onAudioLevel`, respect `prefers-reduced-motion`.
- Settings panel: tier selector, hangover slider, filler-removal toggle, custom
  vocabulary chips input, live latency readout (TTFP / EOS-to-final) rendered in
  a stats footer — the demo doubles as a manual test rig.

## U5. Android IME (voice keyboard) UX

- Keyboard view: full-width waveform strip, large mic toggle, inline partial
  text preview above the strip before commit, backspace and "switch keyboard"
  affordances.
- Commit behavior: stable text commits progressively via `setComposingText`,
  final commit via `commitText`, so the user watches text arrive in the target
  field like typing.
- Both dictation and the preview strip must support RTL rendering for future
  Arabic; verify with an RTL sample string.

## U6. Accessibility

- All demo controls labeled for screen readers; listening state announced via
  live region; WCAG AA contrast; full keyboard operability of the web demo
  (space to toggle mic).

## U7. UX Gates (harness-enforced where possible)

- Partial text visible within 500 ms of speech onset in the web demo (automated
  via Playwright with a fixture audio stream).
- No layout shift when partials update (CLS ≈ 0 on transcript canvas).
- Every error code has a rendered recovery UI (snapshot tests).
- `docs/UX.md` documents the full state-feedback map with a mermaid state
  diagram.

## Repository Structure

```
xvoice/
  core/                 Rust engine (T1–T7)
  bindings/android/     Kotlin AAR, NNAPI config
  bindings/ios/         Swift Package, CoreML config
  bindings/web/         npm pkg, wasm-bindgen, AudioWorklet capture
  ime/android/          InputMethodService per U5
  registry/             schema, validator, router, export-tools CLI
  harness/              eval + bench suite
  demos/web/            React app per U4
  demos/android/        minimal Activity demo
  docs/                 ARCHITECTURE.md API.md INTEGRATION.md UX.md DECISIONS.md
  scripts/              model fetch/export, CI
  PROGRESS.md BLOCKED.md LICENSES.md README.md
```

## Harness (Phase 0, before engine)

1. `scripts/fetch_models.sh`: Silero VAD + Moonshine v2 ONNX from official HF
   repos, sha256 verified; export via official moonshine package if ONNX not
   published.
2. `harness/data/`: 20–30 LibriSpeech test-clean clips with references, 16 kHz
   mono WAV, plus 10 silence-padded and 5 corrupted/empty clips for fuzz.
3. `harness/wer.py` (jiwer, normalized), `harness/latency`: real-time 80 ms
   chunk feed measuring TTFP and EOS-to-final p50/p95, `harness/memory`: RSS
   peak per tier.
4. `harness/router_corpus.json`: 50 command variations + 20 pure-dictation
   utterances.
5. `harness/run_all.sh`: build + unit tests + WER + latency + memory + router
   accuracy → single scoreboard table.
6. Gates: WER ≤ 12% Tiny / ≤ 8% Base; TTFP p50 ≤ 500 ms in-harness; zero panics
   on fuzz set; router ≥ 90% accuracy, 0 false intents on dictation set; memory
   within ceilings.

## Phases

- Phase 0: Scaffold + harness against a stub engine. Gate: `run_all.sh` runs
  end to end.
- Phase 1: Core engine T1–T4 + T5 state machine. Gate: all scoreboard gates
  pass on desktop CPU.
- Phase 2: Bindings (UniFFI Kotlin/Swift, wasm-bindgen web + AudioWorklet).
  Gate: per-binding smoke test transcribes a WAV identically to core.
- Phase 3: Registry + router + export-tools CLI (T7). Gate: router gates pass.
- Phase 4: Web demo per U4 with Playwright UX gates; Android demo Activity; IME
  per U5 compile-verified. Gate: U7 checks green.
- Phase 5: Hardening (fuzz, memory), API.md from UniFFI IDL, INTEGRATION.md
  snippets (no comments), UX.md, ARCHITECTURE.md with mermaid, README
  scoreboard.

## Final Deliverable

`FINAL_REPORT.md`: what was built, scoreboard numbers, blocked items with
proposed fixes, prioritized next steps (on-device NPU benchmarking, manifest
signing, model-based punctuation, Arabic ASR tier evaluation). Repo must build
from clean clone with documented commands.
