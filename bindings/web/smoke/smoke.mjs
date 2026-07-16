import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";
import * as ort from "onnxruntime-web";
import initWasm, * as wasmExports from "../pkg/xvoice_wasm.js";
import { XVoiceWeb } from "../src/index.js";

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..", "..");

function readWavF32(path) {
  const buffer = readFileSync(path);
  let offset = 12;
  while (offset < buffer.length) {
    const chunkId = buffer.toString("ascii", offset, offset + 4);
    const chunkSize = buffer.readUInt32LE(offset + 4);
    if (chunkId === "data") {
      const samples = new Float32Array(chunkSize / 4);
      for (let i = 0; i < samples.length; i++) {
        samples[i] = buffer.readFloatLE(offset + 8 + i * 4);
      }
      return samples;
    }
    offset += 8 + chunkSize + (chunkSize % 2);
  }
  throw new Error("no data chunk");
}

const wasmBytes = readFileSync(
  join(root, "bindings", "web", "pkg", "xvoice_wasm_bg.wasm"),
);
await initWasm({ module_or_path: wasmBytes });

ort.env.wasm.numThreads = 1;

const engine = await XVoiceWeb.create({
  ort,
  wasm: wasmExports,
  tier: "tiny",
  hangoverMs: 600,
  rawTranscripts: false,
  tokenizerJson: readFileSync(join(root, "models", "tiny", "tokenizer.json"), "utf8"),
  modelUrls: {
    vad: new Uint8Array(readFileSync(join(root, "models", "vad", "silero_vad.onnx"))),
    encoder: new Uint8Array(
      readFileSync(join(root, "models", "tiny", "quantized", "encoder_model.onnx")),
    ),
    decoder: new Uint8Array(
      readFileSync(
        join(root, "models", "tiny", "quantized", "decoder_model_merged.onnx"),
      ),
    ),
  },
});

const finals = [];
const partials = [];
engine.on("final", (event) => finals.push(event.text));
engine.on("partial", () => partials.push(1));
engine.on("speechstart", (event) => console.log("speech start at", event.tAudioMs));

const samples = readWavF32(
  join(root, "harness", "data", "clean", "1221-135767-0013.wav"),
);
engine.startListening();
await engine.pushSamples(samples);
await engine.stopListening();

const text = finals.join(" ");
console.log("partials:", partials.length);
console.log("final:", text);
const lower = text.toLowerCase();
if (lower.includes("iron hammer") && lower.includes("governor")) {
  console.log("PASS");
} else {
  console.log("FAIL");
  process.exit(1);
}
