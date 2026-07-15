use crate::events::SAMPLE_RATE;
use rubato::{
    Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction,
};

pub struct StreamResampler {
    inner: Option<SincFixedIn<f32>>,
    input_chunk: usize,
    pending: Vec<f32>,
}

impl StreamResampler {
    pub fn new(input_rate: u32) -> Result<Self, String> {
        if input_rate == SAMPLE_RATE {
            return Ok(Self {
                inner: None,
                input_chunk: 0,
                pending: Vec::new(),
            });
        }
        let input_chunk = (input_rate as usize / 100).max(64);
        let params = SincInterpolationParameters {
            sinc_len: 128,
            f_cutoff: 0.95,
            interpolation: SincInterpolationType::Linear,
            oversampling_factor: 128,
            window: WindowFunction::BlackmanHarris2,
        };
        let inner = SincFixedIn::new(
            SAMPLE_RATE as f64 / input_rate as f64,
            2.0,
            params,
            input_chunk,
            1,
        )
        .map_err(|e| e.to_string())?;
        Ok(Self {
            inner: Some(inner),
            input_chunk,
            pending: Vec::new(),
        })
    }

    pub fn downmix(interleaved: &[f32], channels: usize) -> Vec<f32> {
        if channels <= 1 {
            return interleaved.to_vec();
        }
        interleaved
            .chunks_exact(channels)
            .map(|c| c.iter().sum::<f32>() / channels as f32)
            .collect()
    }

    pub fn process(&mut self, mono: &[f32]) -> Vec<f32> {
        let Some(resampler) = self.inner.as_mut() else {
            return mono.to_vec();
        };
        self.pending.extend_from_slice(mono);
        let mut output = Vec::new();
        while self.pending.len() >= self.input_chunk {
            let chunk: Vec<f32> = self.pending.drain(..self.input_chunk).collect();
            if let Ok(mut out) = resampler.process(&[chunk], None) {
                output.append(&mut out.remove(0));
            }
        }
        output
    }
}
