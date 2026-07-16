use crate::endpoint::VAD_WINDOW;
use crate::events::SAMPLE_RATE;
use ort::session::Session;
use ort::session::builder::GraphOptimizationLevel;
use ort::value::TensorRef;
use std::path::Path;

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

pub use crate::endpoint::{EndpointEvent, Endpointer, OffsetReason, VAD_WINDOW_MS};
