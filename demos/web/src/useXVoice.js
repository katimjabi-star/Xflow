import { useCallback, useEffect, useRef, useState } from "react";

const MODEL_FILES = {
  tiny: [
    ["vad", "/models/vad/silero_vad.onnx", 2.3],
    ["encoder", "/models/tiny/quantized/encoder_model.onnx", 8.0],
    ["decoder", "/models/tiny/quantized/decoder_model_merged.onnx", 20.3],
    ["tokenizer", "/models/tiny/tokenizer.json", 3.3],
  ],
  base: [
    ["vad", "/models/vad/silero_vad.onnx", 2.3],
    ["encoder", "/models/base/quantized/encoder_model.onnx", 24.0],
    ["decoder", "/models/base/quantized/decoder_model_merged.onnx", 43.0],
    ["tokenizer", "/models/base/tokenizer.json", 3.3],
  ],
};

export function modelSizeMb(tier) {
  return Math.round(MODEL_FILES[tier].reduce((sum, [, , mb]) => sum + mb, 0));
}

async function fetchWithProgress(url, onBytes) {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`${url}: ${response.status}`);
  }
  const reader = response.body.getReader();
  const chunks = [];
  for (;;) {
    const { done, value } = await reader.read();
    if (done) {
      break;
    }
    chunks.push(value);
    onBytes(value.length);
  }
  const total = chunks.reduce((sum, chunk) => sum + chunk.length, 0);
  const merged = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.length;
  }
  return merged;
}

export function useXVoice(settings) {
  const [engineState, setEngineState] = useState("idle");
  const [download, setDownload] = useState(null);
  const [error, setError] = useState(null);
  const [utterances, setUtterances] = useState([]);
  const [live, setLive] = useState(null);
  const [level, setLevel] = useState(-90);
  const [inSpeech, setInSpeech] = useState(false);
  const [stats, setStats] = useState({ ttfpMs: null, eosToFinalMs: null });
  const [intents, setIntents] = useState([]);

  const engineRef = useRef(null);
  const routerRef = useRef(null);
  const captureRef = useRef(null);
  const timingRef = useRef({});
  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const initialize = useCallback(async () => {
    if (engineRef.current) {
      return engineRef.current;
    }
    setEngineState("initializing");
    try {
      const [ort, wasmInit] = await Promise.all([
        import("onnxruntime-web"),
        import("@xvoice/web/pkg/xvoice_wasm.js"),
      ]);
      await wasmInit.default();
      const tier = settingsRef.current.tier;
      const files = MODEL_FILES[tier];
      const totalBytes = files.reduce((sum, [, , mb]) => sum + mb * 1024 * 1024, 0);
      let received = 0;
      setDownload({ received: 0, total: totalBytes });
      const buffers = {};
      for (const [key, url] of files) {
        buffers[key] = await fetchWithProgress(url, (n) => {
          received += n;
          setDownload({ received, total: totalBytes });
        });
      }
      setDownload(null);

      ort.env.wasm.numThreads = crossOriginIsolated
        ? Math.min(navigator.hardwareConcurrency ?? 2, 4)
        : 1;

      const { XVoiceWeb } = await import("@xvoice/web");
      const engine = await XVoiceWeb.create({
        ort,
        wasm: wasmInit,
        tier,
        hangoverMs: settingsRef.current.hangoverMs,
        removeFillers: settingsRef.current.removeFillers,
        customVocabulary: settingsRef.current.vocabulary,
        tokenizerJson: new TextDecoder().decode(buffers.tokenizer),
        modelUrls: {
          vad: buffers.vad,
          encoder: buffers.encoder,
          decoder: buffers.decoder,
        },
      });

      const manifest = await (await fetch("/demo_manifest.json")).text();
      routerRef.current = new wasmInit.WasmRouter(manifest);

      engine.on("statechange", ({ state }) => setEngineState(state));
      engine.on("speechstart", () => {
        timingRef.current.speechStartWall = performance.now();
        timingRef.current.firstPartialSeen = false;
        window.__xvoiceMetrics = window.__xvoiceMetrics || {};
        window.__xvoiceMetrics.onsetWall = timingRef.current.speechStartWall;
        setInSpeech(true);
      });
      engine.on("audiolevel", ({ rmsDb }) => setLevel(rmsDb));
      engine.on("partial", ({ stable, volatile: volatileText }) => {
        if (!timingRef.current.firstPartialSeen) {
          timingRef.current.firstPartialSeen = true;
          const ttfp = performance.now() - timingRef.current.speechStartWall;
          window.__xvoiceMetrics.firstPartialWall = performance.now();
          window.__xvoiceMetrics.ttfpMs = ttfp;
          setStats((s) => ({ ...s, ttfpMs: Math.round(ttfp) }));
        }
        setLive({ stable, volatile: volatileText });
      });
      engine.on("speechend", () => {
        timingRef.current.speechEndWall = performance.now();
        setInSpeech(false);
      });
      engine.on("final", ({ text, confidence }) => {
        const eos = performance.now() - timingRef.current.speechEndWall;
        setStats((s) => ({ ...s, eosToFinalMs: Math.round(eos) }));
        setLive(null);
        if (!text) {
          return;
        }
        const mode = settingsRef.current.mode;
        let intent = null;
        if (mode !== "dictation" && routerRef.current) {
          intent = routerRef.current.route(text);
        }
        if (intent) {
          setIntents((list) => [
            { ...intent, utterance: text, at: Date.now() },
            ...list,
          ]);
          setUtterances((list) => [
            ...list,
            { text, confidence, intent: intent.action, settled: true },
          ]);
        } else {
          setUtterances((list) => [
            ...list,
            {
              text,
              confidence,
              noMatch: mode === "command",
              settled: true,
            },
          ]);
        }
      });

      engineRef.current = engine;
      setEngineState("ready");
      return engine;
    } catch (cause) {
      setDownload(null);
      setEngineState("error");
      setError({
        code: "ModelMissing",
        message: cause.message,
        recoverable: true,
      });
      return null;
    }
  }, []);

  const startListening = useCallback(async () => {
    setError(null);
    const engine = await initialize();
    if (!engine) {
      return;
    }
    if (!captureRef.current) {
      try {
        const { createMicCapture } = await import("@xvoice/web/src/capture.js");
        engine.startListening();
        captureRef.current = await createMicCapture(
          engine,
          new URL("@xvoice/web/src/worklet.js", import.meta.url).href,
        );
      } catch (cause) {
        engine.stopListening();
        setError({
          code: "AudioPermissionDenied",
          message: cause.message,
          recoverable: true,
        });
        setEngineState("ready");
        return;
      }
    } else {
      engine.startListening();
    }
  }, [initialize]);

  const stopListening = useCallback(async () => {
    const engine = engineRef.current;
    if (!engine) {
      return;
    }
    if (captureRef.current) {
      await captureRef.current.stop();
      captureRef.current = null;
    }
    await engine.stopListening();
    setInSpeech(false);
    setLive(null);
  }, []);

  useEffect(() => {
    window.__xvoiceInjectError = (code) => {
      const messages = {
        ModelMissing: "The speech model is not on this device yet.",
        ModelCorrupt: "The speech model failed its integrity check.",
        AudioPermissionDenied: "Microphone access is off.",
        AudioDeviceLost: "The microphone disconnected.",
        InferenceFailure: "The recognizer hit an internal fault.",
        ManifestInvalid: "The voice command manifest failed validation.",
        OutOfMemory: "The device ran out of memory for the model.",
      };
      setError({ code, message: messages[code] ?? code, recoverable: true });
    };
    return () => {
      delete window.__xvoiceInjectError;
    };
  }, []);

  return {
    engineState,
    download,
    error,
    setError,
    utterances,
    live,
    level,
    inSpeech,
    stats,
    intents,
    startListening,
    stopListening,
    setCustomVocabulary: (words) =>
      engineRef.current?.setCustomVocabulary(words),
  };
}
