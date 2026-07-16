# XVoice Architecture

One Rust core engine, thin platform bindings, zero audio egress. Everything
below the binding line runs on-device.

```mermaid
flowchart TB
    subgraph capture [Capture layer]
        A1[Android AudioRecord\nVOICE_RECOGNITION]
        A2[iOS AVAudioEngine\nvoiceProcessing]
        A3[Browser AudioWorklet\nAEC/NS/AGC constraints]
        A4[File source\nharness]
    end
    subgraph core [Rust core engine]
        RB[SPSC ring buffer 3 s\ndrop-oldest + frames_dropped]
        RS[Resampler rubato sinc\nany rate to 16 kHz mono f32]
        PR[Pre-roll 240 ms]
        VAD[Silero VAD v5\n512-sample windows h/c state]
        EP[Endpointer\nonset 3x>0.5 offset <0.35 hangover]
        ASR[Moonshine encoder\n+ merged KV-cache decoder greedy]
        ST[Partial stabilizer\nstable prefix / volatile suffix]
        POST[Postproc pipeline\nfillers punctuation ITN caps vocab]
        SM[State machine\nIdle Init Ready Listening Processing Error]
        MM[Model manager\nsha256 resume tier select]
    end
    subgraph route [Voice actions]
        REG[Registry: manifest schema\n+ validator precise paths]
        RTR[Router: normalize, template\nmatch, score >= 0.7]
        EXP[export-tools\nLLM tool-call schema]
    end
    subgraph bindings [Bindings]
        K[Kotlin AAR UniFFI+JNA]
        S[Swift Package UniFFI]
        W[npm pkg: wasm module\n+ onnxruntime-web sessions]
        C[xvoice-cli JSONL events]
    end
    capture --> RB --> RS --> PR --> VAD --> EP
    EP -->|utterance audio| ASR --> ST --> POST --> SM
    POST -->|final text| RTR
    REG --> RTR
    RTR -->|onIntent| bindings
    SM -->|events| bindings
    MM --> ASR
    MM --> VAD
```

## Threading model (native)

- Capture thread: real-time, no allocation in the hot path; pushes 1280-sample
  frames into the lock-free SPSC ring (rtrb). Live sources drop the incoming
  frame on overflow and increment `frames_dropped`; the file source applies
  backpressure instead so offline evaluation is lossless.
- Inference thread: pops frames, feeds VAD windows, drives the endpointer,
  re-encodes the utterance buffer and greedy-decodes a partial every 320 ms of
  new speech, runs a full-context decode at endpoint.
- Callback thread: all events dispatch through an mpsc channel to a dedicated
  thread; bindings marshal to their platform's main thread.

## Event contract

Every surface receives the same events with the same semantics:
`Ready`, `StateChange`, `SpeechStart(t_audio_ms)`, `AudioLevel(rms_db)` at
10 Hz, `Partial(stable, volatile)`, `Final(text, confidence, duration_ms)`,
`SpeechEnd(reason)`, `Intent(action, slots, confidence)`,
`Error(code, message, recoverable)`, `Metrics(frames_dropped)`.

The CLI (`xvoice-cli`) emits these as JSONL with wall-clock timestamps; the
harness measures WER/TTFP/EOS-to-final at exactly the boundary every binding
uses.

## Web binding split

`ort` cannot target wasm32 with full sessions, so the web package is a hybrid
(DECISIONS.md D10): deterministic logic (endpointer, tokenizer, postproc,
stabilizer, router) compiles from the same Rust crates to a 316 KB wasm
module; ONNX sessions run in onnxruntime-web (WASM-SIMD, threaded when
crossOriginIsolated). The JS orchestrator mirrors `engine.rs` frame-for-frame
and is proven byte-identical on the smoke fixture.

## Model inference contract (Moonshine ONNX, DECISIONS.md D5/D6)

- Encoder: raw 16 kHz f32 `[1, samples]` → hidden states `[1, T, H]`
  (tiny H=288, base H=416). No mel frontend.
- Decoder (merged KV-cache): step 0 feeds full ids + zero caches of seq len 1
  with `use_cache_branch=false` (bit-identical to empty caches, which ort
  cannot construct); later steps feed the last id and reuse decoder caches.
  KV layout `[1, heads, seq, dim]` is read from model metadata per tier.
- Streaming: the published exports own no incremental encoder state, so
  partials re-encode the utterance buffer (0.02 s per 10 s audio on M5 Pro);
  finalization is a full-context greedy decode (beam unsupported by the
  merged export — BLOCKED.md T3-BEAM).

## Memory posture

Desktop CPU EP dequantizes INT8 weights to f32 at load, so the 60 MB tiny
ceiling cannot be met on desktop (measured ~250-285 MB; BLOCKED.md MEM-1 has
the full investigation). On-device NNAPI/XNNPACK execute INT8 natively;
device measurement is a FINAL_REPORT next step.
