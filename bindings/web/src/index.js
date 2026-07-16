import {
  FRAME_SAMPLES,
  LEVEL_INTERVAL_MS,
  MIN_UTTERANCE_MS,
  PARTIAL_INTERVAL_MS,
  PREROLL_MS,
  SAMPLE_RATE,
} from "./constants.js";
import { MoonshineWeb, SileroVadWeb } from "./asr.js";

const FRAME_MS = (FRAME_SAMPLES * 1000) / SAMPLE_RATE;

export class XVoiceWeb {
  constructor(parts) {
    Object.assign(this, parts);
    this.listeners = {};
    this.state = "ready";
    this.session = null;
    this.pending = new Float32Array(0);
  }

  static async create(options) {
    const { ort, wasm, modelUrls, tier = "tiny", hangoverMs = 600 } = options;
    const wasmModule = await wasm;
    const tokenizerJson =
      typeof options.tokenizerJson === "string"
        ? options.tokenizerJson
        : await (await fetch(modelUrls.tokenizer)).text();
    const tokenizer = new wasmModule.WasmTokenizer(tokenizerJson);
    const [vad, asr] = await Promise.all([
      SileroVadWeb.load(ort, modelUrls.vad, options),
      MoonshineWeb.load(ort, modelUrls, tokenizer, tier, options),
    ]);
    const post = new wasmModule.WasmPostPipeline(
      options.removeFillers ?? true,
      options.spokenPunctuation ?? true,
      options.inverseTextNormalization ?? true,
      options.capitalization ?? true,
      options.customVocabulary ?? [],
    );
    return new XVoiceWeb({
      wasmModule,
      tokenizer,
      vad,
      asr,
      post,
      hangoverMs,
      rawTranscripts: options.rawTranscripts ?? false,
    });
  }

  on(event, handler) {
    (this.listeners[event] ??= []).push(handler);
    return this;
  }

  emit(event, payload) {
    for (const handler of this.listeners[event] ?? []) {
      handler(payload);
    }
  }

  setState(state) {
    if (this.state !== state) {
      this.state = state;
      this.emit("statechange", { state });
    }
  }

  setCustomVocabulary(words) {
    this.post.set_custom_vocabulary(words);
  }

  startListening() {
    if (this.session) {
      return;
    }
    this.vad.reset();
    this.session = {
      endpointer: new this.wasmModule.WasmEndpointer(this.hangoverMs),
      stabilizer: new this.wasmModule.WasmStabilizer(),
      preroll: new Float32Array(0),
      utterance: [],
      utteranceLength: 0,
      clockMs: 0,
      lastLevelMs: 0,
      lastPartialMs: 0,
      speechStartMs: 0,
      inFlight: Promise.resolve(),
    };
    this.setState("listening");
  }

  pushSamples(samples) {
    if (!this.session) {
      return;
    }
    const merged = new Float32Array(this.pending.length + samples.length);
    merged.set(this.pending);
    merged.set(samples, this.pending.length);
    let offset = 0;
    while (merged.length - offset >= FRAME_SAMPLES) {
      const frame = merged.subarray(offset, offset + FRAME_SAMPLES);
      offset += FRAME_SAMPLES;
      const copy = new Float32Array(frame);
      const session = this.session;
      session.inFlight = session.inFlight.then(() => this.processFrame(copy));
    }
    this.pending = merged.slice(offset);
    return this.session.inFlight;
  }

  async processFrame(frame) {
    const session = this.session;
    if (!session) {
      return;
    }
    session.clockMs += FRAME_MS;
    const clockMs = session.clockMs;
    if (clockMs - session.lastLevelMs >= LEVEL_INTERVAL_MS) {
      session.lastLevelMs = clockMs;
      let sum = 0;
      for (let i = 0; i < frame.length; i++) {
        sum += frame[i] * frame[i];
      }
      const rms = Math.sqrt(sum / frame.length);
      this.emit("audiolevel", {
        rmsDb: 20 * Math.log10(Math.max(rms, 1e-9)),
        tAudioMs: clockMs,
      });
    }

    if (session.endpointer.in_speech()) {
      session.utterance.push(frame);
      session.utteranceLength += frame.length;
    } else {
      const keep = Math.floor((SAMPLE_RATE * PREROLL_MS) / 1000);
      const combined = new Float32Array(session.preroll.length + frame.length);
      combined.set(session.preroll);
      combined.set(frame, session.preroll.length);
      session.preroll =
        combined.length > keep ? combined.slice(combined.length - keep) : combined;
    }

    const probs = await this.vad.feed(frame);
    for (const prob of probs) {
      const event = session.endpointer.feed(prob);
      if (!event) {
        continue;
      }
      if (event.kind === "onset") {
        session.speechStartMs = Math.min(Number(event.at_ms), clockMs);
        session.lastPartialMs = clockMs - PARTIAL_INTERVAL_MS;
        session.utterance = [session.preroll];
        session.utteranceLength = session.preroll.length;
        session.preroll = new Float32Array(0);
        session.stabilizer.reset();
        this.emit("speechstart", { tAudioMs: session.speechStartMs });
      } else {
        this.emit("speechend", {
          reason: event.reason,
          tAudioMs: Math.min(Number(event.at_ms), clockMs),
        });
        await this.finalizeUtterance(clockMs);
      }
    }

    if (
      session.endpointer.in_speech() &&
      clockMs - session.lastPartialMs >= PARTIAL_INTERVAL_MS
    ) {
      session.lastPartialMs = clockMs;
      const audio = concat(session.utterance, session.utteranceLength);
      const hyp = await this.asr.transcribe(audio);
      const stableCount = session.stabilizer.stable_prefix_len(hyp.tokenIds);
      const stable = this.tokenizer.decode(hyp.tokenIds.slice(0, stableCount));
      const volatilePart = hyp.text.startsWith(stable)
        ? hyp.text.slice(stable.length)
        : this.tokenizer.decode(hyp.tokenIds.slice(stableCount));
      if (stable || volatilePart) {
        this.emit("partial", { stable, volatile: volatilePart, tAudioMs: clockMs });
      }
    }
  }

  async finalizeUtterance(clockMs) {
    const session = this.session;
    this.setState("processing");
    const durationMs = (session.utteranceLength / SAMPLE_RATE) * 1000;
    if (durationMs < MIN_UTTERANCE_MS) {
      session.utterance = [];
      session.utteranceLength = 0;
      this.setState("listening");
      return;
    }
    const audio = concat(session.utterance, session.utteranceLength);
    session.utterance = [];
    session.utteranceLength = 0;
    const hyp = await this.asr.transcribe(audio);
    const text = this.rawTranscripts ? hyp.text : this.post.apply(hyp.text);
    this.emit("final", {
      text,
      confidence: hyp.confidence,
      durationMs: Math.round(clockMs - session.speechStartMs),
      tAudioMs: clockMs,
    });
    this.setState("listening");
  }

  async stopListening() {
    const session = this.session;
    if (!session) {
      return;
    }
    await session.inFlight;
    if (session.endpointer.in_speech()) {
      this.emit("speechend", { reason: "eos", tAudioMs: session.clockMs });
      await this.finalizeUtterance(session.clockMs);
    }
    this.session = null;
    this.pending = new Float32Array(0);
    this.setState("ready");
  }
}

function concat(chunks, total) {
  const out = new Float32Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    out.set(chunk, offset);
    offset += chunk.length;
  }
  return out;
}

export { MoonshineWeb, SileroVadWeb };
