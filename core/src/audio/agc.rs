const TARGET_RMS: f32 = 0.06;
const NOISE_FLOOR_RMS: f32 = 0.0015;
const MAX_GAIN: f32 = 14.0;
const MIN_GAIN: f32 = 1.0;
const ATTACK: f32 = 0.35;
const RELEASE: f32 = 0.04;
const PEAK_CEILING: f32 = 0.97;

pub struct AutoGain {
    gain: f32,
    ema_rms: f32,
}

impl AutoGain {
    pub fn new() -> Self {
        Self {
            gain: 1.0,
            ema_rms: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.ema_rms = 0.0;
    }

    pub fn process(&mut self, samples: &mut [f32]) {
        if samples.is_empty() {
            return;
        }
        let mean_square = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        let rms = mean_square.sqrt();
        if rms > NOISE_FLOOR_RMS {
            self.ema_rms = if self.ema_rms == 0.0 {
                rms
            } else {
                self.ema_rms * 0.9 + rms * 0.1
            };
            let desired = (TARGET_RMS / self.ema_rms.max(1e-6)).clamp(MIN_GAIN, MAX_GAIN);
            let speed = if desired < self.gain { ATTACK } else { RELEASE };
            self.gain += (desired - self.gain) * speed;
        }
        if (self.gain - 1.0).abs() < 0.01 {
            return;
        }
        let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let safe_gain = if peak * self.gain > PEAK_CEILING {
            PEAK_CEILING / peak.max(1e-6)
        } else {
            self.gain
        };
        for sample in samples.iter_mut() {
            *sample *= safe_gain;
        }
    }
}

impl Default for AutoGain {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(amplitude: f32) -> Vec<f32> {
        (0..1280)
            .map(|i| (i as f32 * 0.05).sin() * amplitude)
            .collect()
    }

    #[test]
    fn boosts_quiet_speech_toward_target() {
        let mut agc = AutoGain::new();
        let mut last_rms = 0.0f32;
        for _ in 0..60 {
            let mut samples = frame(0.008);
            agc.process(&mut samples);
            let ms = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
            last_rms = ms.sqrt();
        }
        assert!(last_rms > 0.03, "rms {last_rms} still too quiet");
    }

    #[test]
    fn leaves_normal_speech_mostly_unchanged() {
        let mut agc = AutoGain::new();
        let mut samples = frame(0.09);
        agc.process(&mut samples);
        let ms = samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32;
        assert!((ms.sqrt() - 0.0636).abs() < 0.02);
    }

    #[test]
    fn silence_is_never_amplified() {
        let mut agc = AutoGain::new();
        let mut samples = vec![0.0004f32; 1280];
        agc.process(&mut samples);
        assert!(samples.iter().all(|s| s.abs() < 0.001));
    }

    #[test]
    fn never_clips() {
        let mut agc = AutoGain::new();
        for _ in 0..40 {
            let mut quiet = frame(0.01);
            agc.process(&mut quiet);
        }
        let mut loud = frame(0.6);
        agc.process(&mut loud);
        assert!(loud.iter().all(|s| s.abs() <= PEAK_CEILING + 1e-3));
    }
}
