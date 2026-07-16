# Integrating XFlow

## Prerequisites

```
scripts/fetch_models.sh
```

Models land in `models/` (sha256-pinned by `scripts/models.sha256`). Apps ship
or download these to app-private storage via the model manager.

## Android (Kotlin)

Add the AAR (`bindings/android`, gradle module `:xflow-android`) and build the
native library for your ABIs (see `bindings/android/src/main/jniLibs/README.md`
for the `cargo ndk` command).

```kotlin
val engine = XFlow.create(
    XvConfig(
        modelDir = modelDir.absolutePath,
        tier = "tiny",
        quantized = true,
        hangoverMs = 600u,
        removeFillers = true,
        spokenPunctuation = true,
        inverseTextNormalization = true,
        capitalization = true,
        customVocabulary = listOf("XFlow"),
    ),
    object : XvListener {
        override fun onPartial(stable: String, volatile: String, tAudioMs: ULong) {
            transcript.render(stable, volatile)
        }
        override fun onFinal(text: String, confidence: Float, durationMs: ULong) {
            transcript.commit(text)
        }
        override fun onStateChange(state: XvState) {}
        override fun onSpeechStart(tAudioMs: ULong) {}
        override fun onAudioLevel(rmsDb: Float, tAudioMs: ULong) { waveform.push(rmsDb) }
        override fun onIntent(action: String, slots: Map<String, String>, confidence: Float) {}
        override fun onError(code: XvErrorCode, message: String, recoverable: Boolean) {
            errorCard.show(code)
        }
    },
)
engine.startListening()
val recorder = Recorder { frame -> engine.pushFrame(frame.toList()) }
recorder.start()
```

`Recorder` uses `MediaRecorder.AudioSource.VOICE_RECOGNITION` so the platform
applies AEC/AGC/NS.

## iOS (Swift)

Add the Swift package at `bindings/ios` and link `libxflow_ffi`.

```swift
let engine = try XFlow.create(config: config, listener: listener)
try engine.startListening()

let audioEngine = AVAudioEngine()
try audioEngine.inputNode.setVoiceProcessingEnabled(true)
let format = AVAudioFormat(commonFormat: .pcmFormatFloat32,
                           sampleRate: 16000, channels: 1, interleaved: false)!
audioEngine.inputNode.installTap(onBus: 0, bufferSize: 1280, format: format) { buffer, _ in
    let samples = Array(UnsafeBufferPointer(start: buffer.floatChannelData![0],
                                            count: Int(buffer.frameLength)))
    try? engine.pushFrame(samples: samples)
}
try audioEngine.start()
```

## Web (React or any framework)

```js
import * as ort from "onnxruntime-web";
import initWasm, * as wasm from "@xflow/web/pkg/xflow_wasm.js";
import { XFlowWeb } from "@xflow/web";
import { createMicCapture } from "@xflow/web/src/capture.js";

await initWasm();
const engine = await XFlowWeb.create({
  ort,
  wasm,
  tier: "tiny",
  hangoverMs: 600,
  modelUrls: {
    vad: "/models/vad/silero_vad.onnx",
    encoder: "/models/tiny/quantized/encoder_model.onnx",
    decoder: "/models/tiny/quantized/decoder_model_merged.onnx",
    tokenizer: "/models/tiny/tokenizer.json",
  },
});
engine.on("partial", ({ stable, volatile }) => render(stable, volatile));
engine.on("final", ({ text }) => commit(text));
engine.startListening();
const capture = await createMicCapture(
  engine,
  new URL("@xflow/web/src/worklet.js", import.meta.url).href,
);
```

Serve with `Cross-Origin-Opener-Policy: same-origin` and
`Cross-Origin-Embedder-Policy: require-corp` to unlock threaded WASM
inference.

## Voice commands

Register a manifest and route finals:

```js
const router = new wasm.WasmRouter(await (await fetch("/manifest.json")).text());
engine.on("final", ({ text }) => {
  const intent = router.route(text);
  if (intent) dispatch(intent.action, intent.slots);
});
```

Validate manifests in CI:

```
cargo run -p xflow-registry -- validate --manifest app_manifest.json
```

Export the same actions as LLM tool definitions:

```
cargo run -p xflow-registry -- export-tools --manifest app_manifest.json
```

## CLI (evaluation / scripting)

```
cargo run --release -p xflow-core --bin xflow-cli -- \
  --input clip.wav --tier tiny --model-dir models --realtime
```

Emits one JSON event per line; the whole harness is built on this contract.
