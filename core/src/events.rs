use serde::Serialize;

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Idle,
    Initializing,
    Ready,
    Listening,
    Processing,
    Error,
}

#[derive(Serialize, Debug, Clone)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum EngineEvent {
    Ready,
    StateChange {
        state: State,
    },
    SpeechStart {
        t_audio_ms: u64,
    },
    AudioLevel {
        rms_db: f32,
        t_audio_ms: u64,
    },
    Partial {
        stable: String,
        volatile: String,
        t_audio_ms: u64,
    },
    Final {
        text: String,
        confidence: f32,
        duration_ms: u64,
        t_audio_ms: u64,
    },
    SpeechEnd {
        reason: String,
        t_audio_ms: u64,
    },
    Error {
        code: ErrorCode,
        message: String,
        recoverable: bool,
    },
    Metrics {
        frames_dropped: u64,
    },
}

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorCode {
    ModelMissing,
    ModelCorrupt,
    AudioPermissionDenied,
    AudioDeviceLost,
    InferenceFailure,
    ManifestInvalid,
    OutOfMemory,
}

pub const SAMPLE_RATE: u32 = 16000;
pub const FRAME_SAMPLES: usize = 1280;
pub const FRAME_MS: u64 = 80;
