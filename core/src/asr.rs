use crate::tokenizer::Tokenizer;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use std::path::Path;

const TOKENS_PER_SECOND_CAP: usize = 8;

pub struct Moonshine {
    encoder: Session,
    decoder: Session,
    tokenizer: Tokenizer,
    layers: usize,
    kv_heads: usize,
    kv_dim: usize,
}

pub struct Hypothesis {
    pub token_ids: Vec<i64>,
    pub text: String,
    pub confidence: f32,
}

impl Moonshine {
    pub fn load(tier_dir: &Path, quantized: bool, threads: usize) -> Result<Self, String> {
        let variant = if quantized { "quantized" } else { "float" };
        let encoder = build_session(&tier_dir.join(variant).join("encoder_model.onnx"), threads)?;
        let decoder = build_session(
            &tier_dir.join(variant).join("decoder_model_merged.onnx"),
            threads,
        )?;
        let tokenizer = Tokenizer::from_file(&tier_dir.join("tokenizer.json"))?;
        let mut layers = 0usize;
        let mut kv_heads = 8usize;
        let mut kv_dim = 36usize;
        for input in decoder.inputs() {
            if input.name().ends_with(".decoder.key") {
                layers += 1;
                if let ort::value::ValueType::Tensor { shape, .. } = input.dtype() {
                    if let Some(&heads) = shape.get(1)
                        && heads > 0
                    {
                        kv_heads = heads as usize;
                    }
                    if let Some(&dim) = shape.get(3)
                        && dim > 0
                    {
                        kv_dim = dim as usize;
                    }
                }
            }
        }
        Ok(Self {
            encoder,
            decoder,
            tokenizer,
            layers,
            kv_heads,
            kv_dim,
        })
    }

    pub fn transcribe(&mut self, samples: &[f32]) -> Result<Hypothesis, String> {
        if samples.is_empty() {
            return Ok(Hypothesis {
                token_ids: Vec::new(),
                text: String::new(),
                confidence: 0.0,
            });
        }
        let encoder_outputs = self
            .encoder
            .run(ort::inputs![
                "input_values" => TensorRef::from_array_view(([1usize, samples.len()], samples)).map_err(|e| e.to_string())?
            ])
            .map_err(|e| e.to_string())?;
        let (hidden_shape, hidden) = encoder_outputs["last_hidden_state"]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        let hidden_shape: Vec<usize> = hidden_shape.iter().map(|d| *d as usize).collect();
        let hidden = hidden.to_vec();
        drop(encoder_outputs);

        let max_tokens =
            (samples.len() as f64 / 16000.0 * TOKENS_PER_SECOND_CAP as f64).ceil() as usize + 8;
        self.greedy_decode(&hidden, &hidden_shape, max_tokens)
    }

    fn greedy_decode(
        &mut self,
        hidden: &[f32],
        hidden_shape: &[usize],
        max_tokens: usize,
    ) -> Result<Hypothesis, String> {
        let start_id = self.tokenizer.start_id;
        let eos_id = self.tokenizer.eos_id;
        let mut ids = vec![start_id];
        let mut logprob_sum = 0.0f64;
        let mut cache: Vec<(String, Vec<usize>, Vec<f32>)> = Vec::new();
        for layer in 0..self.layers {
            for scope in ["decoder", "encoder"] {
                for kind in ["key", "value"] {
                    cache.push((
                        format!("past_key_values.{layer}.{scope}.{kind}"),
                        vec![1, self.kv_heads, 1, self.kv_dim],
                        vec![0.0; self.kv_heads * self.kv_dim],
                    ));
                }
            }
        }

        for step in 0..max_tokens {
            let step_ids: Vec<i64> = if step == 0 {
                ids.clone()
            } else {
                vec![*ids.last().ok_or("empty ids")?]
            };
            let use_cache = [step > 0];
            let mut feed = ort::inputs![
                "input_ids" => TensorRef::from_array_view(([1usize, step_ids.len()], step_ids.as_slice())).map_err(|e| e.to_string())?,
                "encoder_hidden_states" => TensorRef::from_array_view((hidden_shape.to_vec(), hidden)).map_err(|e| e.to_string())?,
                "use_cache_branch" => TensorRef::from_array_view(([1usize], use_cache.as_slice())).map_err(|e| e.to_string())?
            ];
            for (name, shape, data) in &cache {
                feed.push((
                    name.as_str().into(),
                    TensorRef::from_array_view((shape.clone(), data.as_slice()))
                        .map_err(|e| e.to_string())?
                        .into(),
                ));
            }
            let outputs = self.decoder.run(feed).map_err(|e| e.to_string())?;

            let (logits_shape, logits) = outputs["logits"]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            let vocab = *logits_shape.last().ok_or("scalar logits")? as usize;
            let last_row = &logits[logits.len() - vocab..];
            let (next_id, next_logprob) = argmax_logprob(last_row);

            for (name, shape, data) in cache.iter_mut() {
                let present_name = name.replace("past_key_values.", "present.");
                if step == 0 || present_name.contains(".decoder.") {
                    let (new_shape, new_data) = outputs[present_name.as_str()]
                        .try_extract_tensor::<f32>()
                        .map_err(|e| e.to_string())?;
                    *shape = new_shape.iter().map(|d| *d as usize).collect();
                    *data = new_data.to_vec();
                }
            }

            if next_id == eos_id {
                break;
            }
            ids.push(next_id);
            logprob_sum += next_logprob as f64;
        }

        let generated = ids.len() - 1;
        let confidence = if generated == 0 {
            0.0
        } else {
            (logprob_sum / generated as f64).exp() as f32
        };
        Ok(Hypothesis {
            text: self.tokenizer.decode(&ids),
            token_ids: ids,
            confidence,
        })
    }
}

fn build_session(path: &Path, threads: usize) -> Result<Session, String> {
    let build = || -> ort::Result<Session> {
        Session::builder()?
            .with_optimization_level(GraphOptimizationLevel::Level3)?
            .with_intra_threads(threads)?
            .commit_from_file(path)
    };
    build().map_err(|e| e.to_string())
}

fn argmax_logprob(logits: &[f32]) -> (i64, f32) {
    let mut best = 0usize;
    let mut best_val = f32::NEG_INFINITY;
    let mut max_val = f32::NEG_INFINITY;
    for (i, &v) in logits.iter().enumerate() {
        if v > best_val {
            best_val = v;
            best = i;
        }
        if v > max_val {
            max_val = v;
        }
    }
    let log_sum_exp = max_val + logits.iter().map(|v| (v - max_val).exp()).sum::<f32>().ln();
    (best as i64, best_val - log_sum_exp)
}

pub enum AsrBackend {
    Moonshine(Moonshine),
    Parakeet(crate::parakeet::Parakeet),
}

impl AsrBackend {
    pub fn transcribe(&mut self, samples: &[f32]) -> Result<Hypothesis, String> {
        match self {
            AsrBackend::Moonshine(model) => model.transcribe(samples),
            AsrBackend::Parakeet(model) => model.transcribe(samples),
        }
    }

    pub fn decode(&self, ids: &[i64]) -> String {
        match self {
            AsrBackend::Moonshine(model) => model.tokenizer_decode(ids),
            AsrBackend::Parakeet(model) => model.decode_tokens(ids),
        }
    }
}

pub struct StreamingAsr {
    utterance: Vec<f32>,
    previous_hypothesis: Vec<i64>,
    stable_count: usize,
}

impl StreamingAsr {
    pub fn new() -> Self {
        Self {
            utterance: Vec::new(),
            previous_hypothesis: Vec::new(),
            stable_count: 0,
        }
    }

    pub fn begin(&mut self, preroll: Vec<f32>) {
        self.utterance = preroll;
        self.previous_hypothesis.clear();
        self.stable_count = 0;
    }

    pub fn append(&mut self, samples: &[f32]) {
        self.utterance.extend_from_slice(samples);
    }

    pub fn duration_ms(&self) -> u64 {
        (self.utterance.len() as u64 * 1000) / 16000
    }

    pub fn partial(&mut self, model: &mut AsrBackend) -> Result<(String, String), String> {
        let hyp = model.transcribe(&self.utterance)?;
        let shared = self
            .previous_hypothesis
            .iter()
            .zip(hyp.token_ids.iter())
            .take_while(|(a, b)| a == b)
            .count();
        self.stable_count = shared.min(hyp.token_ids.len());
        let stable = model.decode(&hyp.token_ids[..self.stable_count]);
        let volatile = if hyp.text.starts_with(&stable) {
            hyp.text[stable.len()..].to_string()
        } else {
            model.decode(&hyp.token_ids[self.stable_count..])
        };
        self.previous_hypothesis = hyp.token_ids;
        Ok((stable, volatile))
    }

    pub fn finalize(&mut self, model: &mut AsrBackend) -> Result<Hypothesis, String> {
        let hyp = model.transcribe(&self.utterance)?;
        self.utterance = Vec::new();
        self.previous_hypothesis.clear();
        self.stable_count = 0;
        Ok(hyp)
    }

    pub fn take_audio(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.utterance)
    }
}

impl Default for StreamingAsr {
    fn default() -> Self {
        Self::new()
    }
}

impl Moonshine {
    pub fn tokenizer_decode(&self, ids: &[i64]) -> String {
        self.tokenizer.decode(ids)
    }
}
