use crate::events::SAMPLE_RATE;
use ort::session::builder::GraphOptimizationLevel;
use ort::session::Session;
use ort::value::TensorRef;
use std::path::Path;

pub const VAD_WINDOW: usize = 512;
pub const VAD_WINDOW_MS: u64 = (VAD_WINDOW as u64 * 1000) / SAMPLE_RATE as u64;
const ONSET_PROB: f32 = 0.5;
const ONSET_WINDOWS: usize = 3;
const OFFSET_PROB: f32 = 0.35;

pub struct SileroVad {
    session: Session,
    state: Vec<f32>,
    window: Vec<f32>,
}

impl SileroVad {
    pub fn load(model_path: &Path) -> Result<Self, String> {
        let build = || -> ort::Result<Session> {
            Session::builder()?
                .with_optimization_level(GraphOptimizationLevel::Level3)?
                .with_intra_threads(1)?
                .commit_from_file(model_path)
        };
        let session = build().map_err(|e| e.to_string())?;
        Ok(Self {
            session,
            state: vec![0.0; 2 * 128],
            window: Vec::with_capacity(VAD_WINDOW),
        })
    }

    pub fn reset(&mut self) {
        self.state.iter_mut().for_each(|v| *v = 0.0);
        self.window.clear();
    }

    pub fn feed(&mut self, samples: &[f32]) -> Result<Vec<f32>, String> {
        let mut probs = Vec::new();
        for &sample in samples {
            self.window.push(sample);
            if self.window.len() == VAD_WINDOW {
                probs.push(self.infer_window()?);
                self.window.clear();
            }
        }
        Ok(probs)
    }

    fn infer_window(&mut self) -> Result<f32, String> {
        let sr = [SAMPLE_RATE as i64];
        let outputs = self
            .session
            .run(ort::inputs![
                "input" => TensorRef::from_array_view(([1usize, VAD_WINDOW], self.window.as_slice())).map_err(|e| e.to_string())?,
                "state" => TensorRef::from_array_view(([2usize, 1, 128], self.state.as_slice())).map_err(|e| e.to_string())?,
                "sr" => TensorRef::from_array_view(([1usize], sr.as_slice())).map_err(|e| e.to_string())?
            ])
            .map_err(|e| e.to_string())?;
        let (_, prob) = outputs["output"]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        let (_, new_state) = outputs["stateN"]
            .try_extract_tensor::<f32>()
            .map_err(|e| e.to_string())?;
        self.state.copy_from_slice(new_state);
        Ok(prob[0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointEvent {
    Onset { at_ms: u64 },
    Offset { at_ms: u64, reason: OffsetReason },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffsetReason {
    Endpoint,
    MaxDuration,
    StreamEnd,
}

impl OffsetReason {
    pub fn as_str(&self) -> &'static str {
        match self {
            OffsetReason::Endpoint => "endpoint",
            OffsetReason::MaxDuration => "max_duration",
            OffsetReason::StreamEnd => "eos",
        }
    }
}

pub struct Endpointer {
    hangover_ms: u64,
    max_utterance_ms: u64,
    in_speech: bool,
    consecutive_onset: usize,
    silence_ms: u64,
    utterance_ms: u64,
    clock_ms: u64,
}

impl Endpointer {
    pub fn new(hangover_ms: u64) -> Self {
        Self {
            hangover_ms: hangover_ms.clamp(300, 1200),
            max_utterance_ms: 30_000,
            in_speech: false,
            consecutive_onset: 0,
            silence_ms: 0,
            utterance_ms: 0,
            clock_ms: 0,
        }
    }

    pub fn reset(&mut self) {
        self.in_speech = false;
        self.consecutive_onset = 0;
        self.silence_ms = 0;
        self.utterance_ms = 0;
        self.clock_ms = 0;
    }

    pub fn in_speech(&self) -> bool {
        self.in_speech
    }

    pub fn feed(&mut self, prob: f32) -> Option<EndpointEvent> {
        self.clock_ms += VAD_WINDOW_MS;
        if !self.in_speech {
            if prob > ONSET_PROB {
                self.consecutive_onset += 1;
                if self.consecutive_onset >= ONSET_WINDOWS {
                    self.in_speech = true;
                    self.silence_ms = 0;
                    self.utterance_ms = (ONSET_WINDOWS as u64) * VAD_WINDOW_MS;
                    let at_ms = self
                        .clock_ms
                        .saturating_sub(self.utterance_ms);
                    return Some(EndpointEvent::Onset { at_ms });
                }
            } else {
                self.consecutive_onset = 0;
            }
            return None;
        }
        self.utterance_ms += VAD_WINDOW_MS;
        if prob < OFFSET_PROB {
            self.silence_ms += VAD_WINDOW_MS;
        } else {
            self.silence_ms = 0;
        }
        if self.silence_ms >= self.hangover_ms {
            self.finish_utterance();
            return Some(EndpointEvent::Offset {
                at_ms: self.clock_ms.saturating_sub(self.silence_ms),
                reason: OffsetReason::Endpoint,
            });
        }
        if self.utterance_ms >= self.max_utterance_ms {
            self.finish_utterance();
            return Some(EndpointEvent::Offset {
                at_ms: self.clock_ms,
                reason: OffsetReason::MaxDuration,
            });
        }
        None
    }

    fn finish_utterance(&mut self) {
        self.in_speech = false;
        self.consecutive_onset = 0;
        self.silence_ms = 0;
        self.utterance_ms = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn onset_after_three_windows_offset_after_hangover() {
        let mut ep = Endpointer::new(600);
        assert!(ep.feed(0.9).is_none());
        assert!(ep.feed(0.9).is_none());
        let onset = ep.feed(0.9);
        assert!(matches!(onset, Some(EndpointEvent::Onset { .. })));
        assert!(ep.in_speech());
        let windows_for_hangover = (600 / VAD_WINDOW_MS) as usize + 1;
        let mut offset = None;
        for _ in 0..windows_for_hangover {
            offset = ep.feed(0.1);
        }
        assert!(matches!(
            offset,
            Some(EndpointEvent::Offset {
                reason: OffsetReason::Endpoint,
                ..
            })
        ));
        assert!(!ep.in_speech());
    }

    #[test]
    fn brief_blip_does_not_trigger_onset() {
        let mut ep = Endpointer::new(600);
        assert!(ep.feed(0.9).is_none());
        assert!(ep.feed(0.2).is_none());
        assert!(ep.feed(0.9).is_none());
        assert!(ep.feed(0.2).is_none());
        assert!(!ep.in_speech());
    }

    #[test]
    fn max_duration_forces_offset() {
        let mut ep = Endpointer::new(600);
        ep.feed(0.9);
        ep.feed(0.9);
        ep.feed(0.9);
        let mut forced = None;
        for _ in 0..(30_000 / VAD_WINDOW_MS as usize + 2) {
            forced = ep.feed(0.9);
            if forced.is_some() {
                break;
            }
        }
        assert!(matches!(
            forced,
            Some(EndpointEvent::Offset {
                reason: OffsetReason::MaxDuration,
                ..
            })
        ));
    }
}
