use crate::events::SAMPLE_RATE;
use std::path::Path;

pub enum WavError {
    Unreadable(String),
    Unsupported(String),
}

pub fn read_mono_f32(path: &Path) -> Result<Vec<f32>, WavError> {
    let reader = hound::WavReader::open(path).map_err(|e| WavError::Unreadable(e.to_string()))?;
    let spec = reader.spec();
    if spec.sample_rate != SAMPLE_RATE {
        return Err(WavError::Unsupported(format!(
            "expected {} Hz, got {}",
            SAMPLE_RATE, spec.sample_rate
        )));
    }
    let channels = spec.channels as usize;
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader
            .into_samples::<f32>()
            .collect::<Result<_, _>>()
            .map_err(|e| WavError::Unreadable(e.to_string()))?,
        hound::SampleFormat::Int => {
            let shift = spec.bits_per_sample.saturating_sub(1);
            let scale = 1.0f32 / (1i64 << shift) as f32;
            reader
                .into_samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<Result<_, _>>()
                .map_err(|e| WavError::Unreadable(e.to_string()))?
        }
    };
    if channels <= 1 {
        return Ok(interleaved);
    }
    Ok(interleaved
        .chunks_exact(channels)
        .map(|c| c.iter().sum::<f32>() / channels as f32)
        .collect())
}
