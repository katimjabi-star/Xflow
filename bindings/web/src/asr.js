import { TIERS, TOKENS_PER_SECOND_CAP, SAMPLE_RATE } from "./constants.js";

export class MoonshineWeb {
  constructor(ort, encoderSession, decoderSession, tokenizer, tier) {
    this.ort = ort;
    this.encoder = encoderSession;
    this.decoder = decoderSession;
    this.tokenizer = tokenizer;
    this.layout = TIERS[tier];
  }

  static async load(ort, modelUrls, tokenizer, tier, options = {}) {
    const sessionOptions = {
      executionProviders: options.executionProviders ?? ["wasm"],
      graphOptimizationLevel: "all",
      intraOpNumThreads: options.threads ?? 1,
    };
    const [encoderSession, decoderSession] = await Promise.all([
      ort.InferenceSession.create(modelUrls.encoder, sessionOptions),
      ort.InferenceSession.create(modelUrls.decoder, sessionOptions),
    ]);
    return new MoonshineWeb(ort, encoderSession, decoderSession, tokenizer, tier);
  }

  async transcribe(samples) {
    if (!samples.length) {
      return { tokenIds: [], text: "", confidence: 0 };
    }
    const { ort } = this;
    const input = new ort.Tensor("float32", samples, [1, samples.length]);
    const encoderOutputs = await this.encoder.run({ input_values: input });
    const hidden = encoderOutputs.last_hidden_state;
    const maxTokens =
      Math.ceil((samples.length / SAMPLE_RATE) * TOKENS_PER_SECOND_CAP) + 8;
    return this.greedyDecode(hidden, maxTokens);
  }

  async greedyDecode(hidden, maxTokens) {
    const { ort, layout } = this;
    const startId = this.tokenizer.start_id();
    const eosId = this.tokenizer.eos_id();
    const ids = [startId];
    let logprobSum = 0;
    const cache = new Map();
    for (let layer = 0; layer < layout.layers; layer++) {
      for (const scope of ["decoder", "encoder"]) {
        for (const kind of ["key", "value"]) {
          cache.set(
            `past_key_values.${layer}.${scope}.${kind}`,
            new ort.Tensor(
              "float32",
              new Float32Array(layout.kvHeads * layout.kvDim),
              [1, layout.kvHeads, 1, layout.kvDim],
            ),
          );
        }
      }
    }

    for (let step = 0; step < maxTokens; step++) {
      const stepIds = step === 0 ? ids : [ids[ids.length - 1]];
      const feed = {
        input_ids: new ort.Tensor(
          "int64",
          BigInt64Array.from(stepIds.map(BigInt)),
          [1, stepIds.length],
        ),
        encoder_hidden_states: hidden,
        use_cache_branch: new ort.Tensor("bool", [step > 0], [1]),
      };
      for (const [name, tensor] of cache) {
        feed[name] = tensor;
      }
      const outputs = await this.decoder.run(feed);
      const logits = outputs.logits;
      const vocab = logits.dims[logits.dims.length - 1];
      const data = logits.data;
      const offset = data.length - vocab;
      let best = 0;
      let bestVal = -Infinity;
      let maxVal = -Infinity;
      for (let i = 0; i < vocab; i++) {
        const v = data[offset + i];
        if (v > bestVal) {
          bestVal = v;
          best = i;
        }
        if (v > maxVal) {
          maxVal = v;
        }
      }
      let sumExp = 0;
      for (let i = 0; i < vocab; i++) {
        sumExp += Math.exp(data[offset + i] - maxVal);
      }
      const logprob = bestVal - (maxVal + Math.log(sumExp));

      for (const name of cache.keys()) {
        const presentName = name.replace("past_key_values.", "present.");
        if (step === 0 || presentName.includes(".decoder.")) {
          cache.set(name, outputs[presentName]);
        }
      }

      if (best === Number(eosId)) {
        break;
      }
      ids.push(best);
      logprobSum += logprob;
    }

    const generated = ids.length - 1;
    const confidence = generated === 0 ? 0 : Math.exp(logprobSum / generated);
    const idArray = BigInt64Array.from(ids.map(BigInt));
    return {
      tokenIds: idArray,
      text: this.tokenizer.decode(idArray),
      confidence,
    };
  }
}

export class SileroVadWeb {
  constructor(ort, session) {
    this.ort = ort;
    this.session = session;
    this.state = new Float32Array(2 * 128);
    this.window = new Float32Array(512);
    this.windowFill = 0;
  }

  static async load(ort, modelUrl, options = {}) {
    const session = await ort.InferenceSession.create(modelUrl, {
      executionProviders: options.executionProviders ?? ["wasm"],
      graphOptimizationLevel: "all",
      intraOpNumThreads: 1,
    });
    return new SileroVadWeb(ort, session);
  }

  reset() {
    this.state.fill(0);
    this.windowFill = 0;
  }

  async feed(samples) {
    const probs = [];
    for (let i = 0; i < samples.length; i++) {
      this.window[this.windowFill++] = samples[i];
      if (this.windowFill === 512) {
        probs.push(await this.inferWindow());
        this.windowFill = 0;
      }
    }
    return probs;
  }

  async inferWindow() {
    const { ort } = this;
    const outputs = await this.session.run({
      input: new ort.Tensor("float32", this.window, [1, 512]),
      state: new ort.Tensor("float32", this.state, [2, 1, 128]),
      sr: new ort.Tensor("int64", BigInt64Array.from([16000n]), [1]),
    });
    this.state.set(outputs.stateN.data);
    return outputs.output.data[0];
  }
}
