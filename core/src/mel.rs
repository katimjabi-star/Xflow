use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::path::Path;
use std::sync::Arc;

const N_FFT: usize = 512;
const WIN_LENGTH: usize = 400;
const HOP_LENGTH: usize = 160;
const PREEMPH: f32 = 0.97;
const LOG_ZERO_GUARD: f32 = 5.960_464_5e-8;
pub const N_MELS: usize = 128;
const N_FREQS: usize = N_FFT / 2 + 1;

pub struct MelExtractor {
    fbanks: Vec<f32>,
    window: Vec<f32>,
    fft: Arc<dyn Fft<f32>>,
}

impl MelExtractor {
    pub fn load(fbank_path: &Path) -> Result<Self, String> {
        let raw = std::fs::read(fbank_path).map_err(|e| e.to_string())?;
        if raw.len() != N_FREQS * N_MELS * 4 {
            return Err(format!(
                "mel filterbank size mismatch: {} bytes, expected {}",
                raw.len(),
                N_FREQS * N_MELS * 4
            ));
        }
        let fbanks = raw
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .collect();
        let pad = (N_FFT - WIN_LENGTH) / 2;
        let mut window = vec![0.0f32; N_FFT];
        for (i, slot) in window.iter_mut().skip(pad).take(WIN_LENGTH).enumerate() {
            let phase = 2.0 * std::f32::consts::PI * i as f32 / (WIN_LENGTH as f32 - 1.0);
            *slot = 0.5 - 0.5 * phase.cos();
        }
        Ok(Self {
            fbanks,
            window,
            fft: FftPlanner::new().plan_fft_forward(N_FFT),
        })
    }

    pub fn extract(&self, samples: &[f32]) -> (Vec<f32>, usize) {
        let mut wave = Vec::with_capacity(samples.len() + N_FFT);
        wave.extend(std::iter::repeat_n(0.0f32, N_FFT / 2));
        if samples.is_empty() {
            wave.push(0.0);
        } else {
            wave.push(samples[0] - PREEMPH * 0.0);
            for i in 1..samples.len() {
                wave.push(samples[i] - PREEMPH * samples[i - 1]);
            }
        }
        wave.extend(std::iter::repeat_n(0.0f32, N_FFT / 2));

        let n_frames_unpadded = samples.len() / HOP_LENGTH;
        let n_frames = (wave.len().saturating_sub(N_FFT)) / HOP_LENGTH + 1;
        let mut log_mels = vec![0.0f32; n_frames * N_MELS];
        let mut buffer = vec![Complex::new(0.0f32, 0.0f32); N_FFT];
        let mut power = vec![0.0f32; N_FREQS];

        for frame in 0..n_frames {
            let start = frame * HOP_LENGTH;
            for i in 0..N_FFT {
                buffer[i] = Complex::new(wave[start + i] * self.window[i], 0.0);
            }
            self.fft.process(&mut buffer);
            for (i, value) in power.iter_mut().enumerate() {
                *value = buffer[i].norm_sqr();
            }
            let row = &mut log_mels[frame * N_MELS..(frame + 1) * N_MELS];
            for (mel, slot) in row.iter_mut().enumerate() {
                let mut energy = 0.0f32;
                for (freq, p) in power.iter().enumerate() {
                    energy += p * self.fbanks[freq * N_MELS + mel];
                }
                *slot = (energy + LOG_ZERO_GUARD).ln();
            }
        }

        let valid = n_frames_unpadded.min(n_frames).max(1);
        let mut features = vec![0.0f32; N_MELS * n_frames];
        for mel in 0..N_MELS {
            let mut mean = 0.0f64;
            for frame in 0..valid {
                mean += log_mels[frame * N_MELS + mel] as f64;
            }
            mean /= valid as f64;
            let mut var = 0.0f64;
            for frame in 0..valid {
                let d = log_mels[frame * N_MELS + mel] as f64 - mean;
                var += d * d;
            }
            var /= (valid.max(2) - 1) as f64;
            let denom = var.sqrt() as f32 + 1e-5;
            for frame in 0..valid {
                features[mel * n_frames + frame] =
                    (log_mels[frame * N_MELS + mel] - mean as f32) / denom;
            }
        }
        (features, valid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extracts_normalized_features() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../models/accurate/mel_fbanks_128.bin");
        if !path.exists() {
            eprintln!("fbanks missing; skipping");
            return;
        }
        let extractor = MelExtractor::load(&path).unwrap();
        let samples: Vec<f32> = (0..16000).map(|i| (i as f32 * 0.07).sin() * 0.4).collect();
        let (features, frames) = extractor.extract(&samples);
        assert_eq!(frames, 100);
        assert!(features.len() >= N_MELS * frames);
        let mean: f32 =
            features[..frames].iter().sum::<f32>() / frames as f32;
        assert!(mean.abs() < 0.35, "per-feature mean {mean} not near zero");
    }
}
