use crate::asr::Hypothesis;
use crate::mel::{MelExtractor, N_MELS};
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use std::path::Path;

const BLANK_ID: usize = 1024;
const VOCAB_SIZE: usize = 1025;
const MAX_TOKENS_PER_STEP: usize = 10;
const STATE_LAYERS: usize = 2;
const STATE_DIM: usize = 640;

pub struct Parakeet {
    encoder: Session,
    decoder_joint: Session,
    mel: MelExtractor,
    vocab: Vec<String>,
}

impl Parakeet {
    pub fn load(dir: &Path, threads: usize) -> Result<Self, String> {
        let encoder = build_session(&dir.join("encoder-model.int8.onnx"), threads)?;
        let decoder_joint = build_session(&dir.join("decoder_joint-model.int8.onnx"), 1)?;
        let mel = MelExtractor::load(&dir.join("mel_fbanks_128.bin"))?;
        let mut vocab = vec![String::new(); VOCAB_SIZE];
        let raw = std::fs::read_to_string(dir.join("vocab.txt")).map_err(|e| e.to_string())?;
        for line in raw.lines() {
            if let Some((token, id)) = line.rsplit_once(' ') {
                if let Ok(index) = id.parse::<usize>() {
                    if index < VOCAB_SIZE {
                        vocab[index] = token.to_string();
                    }
                }
            }
        }
        Ok(Self {
            encoder,
            decoder_joint,
            mel,
            vocab,
        })
    }

    pub fn transcribe(&mut self, samples: &[f32]) -> Result<Hypothesis, String> {
        if samples.len() < 480 {
            return Ok(Hypothesis {
                token_ids: Vec::new(),
                text: String::new(),
                confidence: 0.0,
            });
        }
        let (features, n_frames) = self.mel.extract(samples);
        let length = [n_frames as i64];
        let encoder_outputs = self
            .encoder
            .run(ort::inputs![
                "audio_signal" => TensorRef::from_array_view(([1usize, N_MELS, features.len() / N_MELS], features.as_slice())).map_err(|e| e.to_string())?,
                "length" => TensorRef::from_array_view(([1usize], length.as_slice())).map_err(|e| e.to_string())?
            ])
            .map_err(|e| e.to_string())?;
        let (enc_shape, encoded) = encoder_outputs["outputs"]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        let hidden = enc_shape[1] as usize;
        let enc_len_out = encoder_outputs["encoded_lengths"]
            .try_extract_tensor::<i64>()
            .map_err(|e| e.to_string())?
            .1[0] as usize;
        let time_steps = enc_shape[2] as usize;
        let enc_len = enc_len_out.min(time_steps);
        let encoded = encoded.to_vec();
        drop(encoder_outputs);

        let mut state_1 = vec![0.0f32; STATE_LAYERS * STATE_DIM];
        let mut state_2 = vec![0.0f32; STATE_LAYERS * STATE_DIM];
        let mut tokens: Vec<i64> = Vec::new();
        let mut logprob_sum = 0.0f64;
        let mut frame_vec = vec![0.0f32; hidden];
        let mut t = 0usize;
        let mut emitted = 0usize;

        while t < enc_len {
            for (h, slot) in frame_vec.iter_mut().enumerate() {
                *slot = encoded[h * time_steps + t];
            }
            let last_token = [*tokens.last().unwrap_or(&(BLANK_ID as i64)) as i32];
            let target_length = [1i32];
            let outputs = self
                .decoder_joint
                .run(ort::inputs![
                    "encoder_outputs" => TensorRef::from_array_view(([1usize, hidden, 1], frame_vec.as_slice())).map_err(|e| e.to_string())?,
                    "targets" => TensorRef::from_array_view(([1usize, 1], last_token.as_slice())).map_err(|e| e.to_string())?,
                    "target_length" => TensorRef::from_array_view(([1usize], target_length.as_slice())).map_err(|e| e.to_string())?,
                    "input_states_1" => TensorRef::from_array_view(([STATE_LAYERS, 1, STATE_DIM], state_1.as_slice())).map_err(|e| e.to_string())?,
                    "input_states_2" => TensorRef::from_array_view(([STATE_LAYERS, 1, STATE_DIM], state_2.as_slice())).map_err(|e| e.to_string())?
                ])
                .map_err(|e| e.to_string())?;
            let (_, joint) = outputs["outputs"]
                .try_extract_tensor::<f32>()
                .map_err(|e| e.to_string())?;
            let token_logits = &joint[..VOCAB_SIZE];
            let duration_logits = &joint[VOCAB_SIZE..];
            let (token, token_logprob) = argmax_logprob(token_logits);
            let step = argmax(duration_logits);

            if token != BLANK_ID {
                let (_, new_state_1) = outputs["output_states_1"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| e.to_string())?;
                let (_, new_state_2) = outputs["output_states_2"]
                    .try_extract_tensor::<f32>()
                    .map_err(|e| e.to_string())?;
                state_1.copy_from_slice(new_state_1);
                state_2.copy_from_slice(new_state_2);
                tokens.push(token as i64);
                logprob_sum += token_logprob as f64;
                emitted += 1;
            }

            if step > 0 {
                t += step;
                emitted = 0;
            } else if token == BLANK_ID || emitted >= MAX_TOKENS_PER_STEP {
                t += 1;
                emitted = 0;
            }
        }

        let confidence = if tokens.is_empty() {
            0.0
        } else {
            (logprob_sum / tokens.len() as f64).exp() as f32
        };
        Ok(Hypothesis {
            text: self.decode_tokens(&tokens),
            token_ids: tokens,
            confidence,
        })
    }

    pub fn decode_tokens(&self, ids: &[i64]) -> String {
        let mut text = String::new();
        for &id in ids {
            if let Some(piece) = self.vocab.get(id as usize) {
                text.push_str(piece);
            }
        }
        text.replace('\u{2581}', " ").trim().to_string()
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

fn argmax(values: &[f32]) -> usize {
    let mut best = 0usize;
    let mut best_val = f32::NEG_INFINITY;
    for (i, &v) in values.iter().enumerate() {
        if v > best_val {
            best_val = v;
            best = i;
        }
    }
    best
}

fn argmax_logprob(logits: &[f32]) -> (usize, f32) {
    let best = argmax(logits);
    let max_val = logits[best];
    let log_sum_exp =
        max_val + logits.iter().map(|v| (v - max_val).exp()).sum::<f32>().ln();
    (best, logits[best] - log_sum_exp)
}
