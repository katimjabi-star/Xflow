# XVoice API Reference

The UniFFI surface (Kotlin/Swift) and the web package expose the same model:
create an engine with a config, receive events through a listener, push audio
frames, stop.

## Types

### XvConfig (record)

| Field | Type | Default | Meaning |
|---|---|---|---|
| `model_dir` | string | — | directory containing `vad/`, `tiny/`, `base/` |
| `tier` | string | `"tiny"` | `tiny` or `base`; see tier selection below |
| `quantized` | bool | `true` | INT8 models; `false` falls back to f32 |
| `hangover_ms` | u64 | `600` | endpoint silence, clamped 300–1200 |
| `remove_fillers` | bool | `true` | postproc stage toggle |
| `spoken_punctuation` | bool | `true` | postproc stage toggle |
| `inverse_text_normalization` | bool | `true` | postproc stage toggle |
| `capitalization` | bool | `true` | postproc stage toggle |
| `custom_vocabulary` | list<string> | `[]` | casing enforcement + near-miss correction |

### XvState (enum)

`Idle`, `Initializing`, `Ready`, `Listening`, `Processing`, `Error`.
Illegal transitions return typed errors; the engine never panics.

### XvErrorCode (enum)

`ModelMissing`, `ModelCorrupt`, `AudioPermissionDenied`, `AudioDeviceLost`,
`InferenceFailure`, `ManifestInvalid`, `OutOfMemory`.

### XvListener (callback interface)

| Callback | Payload | Cadence |
|---|---|---|
| `on_state_change` | `XvState` | on transition |
| `on_speech_start` | `t_audio_ms` | VAD onset (backdated to true start) |
| `on_audio_level` | `rms_db`, `t_audio_ms` | 10 Hz while listening |
| `on_partial` | `stable`, `volatile`, `t_audio_ms` | every 320 ms of speech |
| `on_final` | `text`, `confidence`, `duration_ms` | at endpoint |
| `on_intent` | `action`, `slots`, `confidence` | command match ≥ 0.7 |
| `on_error` | `code`, `message`, `recoverable` | on fault |

`stable` never retracts once emitted for an utterance; `volatile` may change
between partials. Render stable at full opacity and volatile dimmed.

## Object: XVoice

| Method | Notes |
|---|---|
| `create(config, listener)` | loads models; returns `ModelMissing` before download rather than blocking |
| `start_listening()` | idempotent; resets VAD state |
| `push_frame(samples: [f32])` | any chunk size; engine re-frames to 1280 samples (80 ms) at 16 kHz mono |
| `stop_listening()` | force-finalizes an open utterance (`reason: "eos"`) |
| `state()` | current `XvState` |

### Kotlin

```kotlin
val engine = XVoice.create(config, listener)
engine.startListening()
recorder.start { frame -> engine.pushFrame(frame.toList()) }
engine.stopListening()
```

### Swift

```swift
let engine = try XVoice.create(config: config, listener: listener)
try engine.startListening()
try engine.pushFrame(samples: frame)
try engine.stopListening()
```

### Web (`@xvoice/web`)

```js
const engine = await XVoiceWeb.create({ ort, wasm, tier, modelUrls, ... });
engine.on("partial", ({ stable, volatile }) => ...);
engine.on("final", ({ text, confidence }) => ...);
engine.startListening();
engine.pushSamples(float32Chunk);
await engine.stopListening();
```

`createMicCapture(engine, workletUrl)` wires getUserMedia (with echo
cancellation, noise suppression, auto gain requested) through an AudioWorklet
at 16 kHz.

## Voice action registry (`xvoice-registry`)

- `Manifest::parse(json) -> Result<Manifest, Vec<ValidationError>>` — errors
  carry precise paths (`actions[2].examples: at least 3 examples required`).
- `Router::new(&manifest)`, `route(text) -> Option<IntentMatch>`,
  `route_with_mode(text, Mode) -> RouteOutcome` (Command returns `NoMatch`
  below threshold; Auto falls back to `Dictation`).
- CLI: `xvoice-registry validate|route|export-tools --manifest <path>`.
  `export-tools` emits LLM tool-call JSON schema (name, description,
  input_schema with required slots).
- Web: `new WasmRouter(manifestJson).route(text)` — the identical Rust matcher
  compiled to wasm.

## Model manager

`models.json` registry entries: `{id, version, url, sha256, size, tier, dest}`.
Downloads resume from partial files, verify sha256, rename atomically.
Tier selection: RAM < 3 GB or no accelerator → tiny; overridable in config.
First run returns `ModelMissing` plus a download handle exposing
`{received, total, done, error}` for progress UI.

## Tuning constants (spec-pinned)

16 kHz mono f32, 1280-sample frames. VAD: 512-sample windows, onset p>0.5 ×3,
offset p<0.35 × hangover. Min utterance 250 ms, max 30 s. Partials every
320 ms; token stable after 2 unchanged partials. Pre-roll 240 ms. Router
threshold 0.7. ORT: threads = min(cores, 4), graph optimization ALL.
