pub mod agc;
pub mod file_source;
pub mod preroll;
pub mod resample;
pub mod ring;

use crate::events::FRAME_SAMPLES;

#[derive(Clone)]
pub struct AudioFrame {
    pub samples: Box<[f32; FRAME_SAMPLES]>,
}

impl AudioFrame {
    pub fn from_slice(samples: &[f32]) -> Self {
        let mut buffer = Box::new([0.0f32; FRAME_SAMPLES]);
        let n = samples.len().min(FRAME_SAMPLES);
        buffer[..n].copy_from_slice(&samples[..n]);
        Self { samples: buffer }
    }

    pub fn rms_db(&self) -> f32 {
        let mean_square = self.samples.iter().map(|s| s * s).sum::<f32>() / FRAME_SAMPLES as f32;
        20.0 * mean_square.sqrt().max(1e-9).log10()
    }
}

pub trait AudioSource: Send {
    fn start(&mut self) -> Result<(), String>;
    fn stop(&mut self);
    fn frames(&mut self) -> ring::FrameConsumer;
}
