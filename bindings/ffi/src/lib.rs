use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use xvoice_core::audio::AudioFrame;
use xvoice_core::engine::{Engine, EngineConfig, ListeningSession, Tier};
use xvoice_core::events::{EngineEvent, ErrorCode as CoreErrorCode, State as CoreState};
use xvoice_core::postproc::PostConfig;

uniffi::setup_scaffolding!();

#[derive(uniffi::Enum, Clone, Copy)]
pub enum XvState {
    Idle,
    Initializing,
    Ready,
    Listening,
    Processing,
    Error,
}

impl From<CoreState> for XvState {
    fn from(state: CoreState) -> Self {
        match state {
            CoreState::Idle => XvState::Idle,
            CoreState::Initializing => XvState::Initializing,
            CoreState::Ready => XvState::Ready,
            CoreState::Listening => XvState::Listening,
            CoreState::Processing => XvState::Processing,
            CoreState::Error => XvState::Error,
        }
    }
}

#[derive(uniffi::Enum, Clone, Copy)]
pub enum XvErrorCode {
    ModelMissing,
    ModelCorrupt,
    AudioPermissionDenied,
    AudioDeviceLost,
    InferenceFailure,
    ManifestInvalid,
    OutOfMemory,
}

impl From<CoreErrorCode> for XvErrorCode {
    fn from(code: CoreErrorCode) -> Self {
        match code {
            CoreErrorCode::ModelMissing => XvErrorCode::ModelMissing,
            CoreErrorCode::ModelCorrupt => XvErrorCode::ModelCorrupt,
            CoreErrorCode::AudioPermissionDenied => XvErrorCode::AudioPermissionDenied,
            CoreErrorCode::AudioDeviceLost => XvErrorCode::AudioDeviceLost,
            CoreErrorCode::InferenceFailure => XvErrorCode::InferenceFailure,
            CoreErrorCode::ManifestInvalid => XvErrorCode::ManifestInvalid,
            CoreErrorCode::OutOfMemory => XvErrorCode::OutOfMemory,
        }
    }
}

#[derive(uniffi::Error, Debug)]
pub enum XvError {
    Engine { code: String, detail: String },
}

impl std::fmt::Display for XvError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            XvError::Engine { code, detail } => write!(f, "{code}: {detail}"),
        }
    }
}

impl std::error::Error for XvError {}

#[derive(uniffi::Record)]
pub struct XvConfig {
    pub model_dir: String,
    pub tier: String,
    pub quantized: bool,
    pub hangover_ms: u64,
    pub remove_fillers: bool,
    pub spoken_punctuation: bool,
    pub inverse_text_normalization: bool,
    pub capitalization: bool,
    pub custom_vocabulary: Vec<String>,
}

#[derive(uniffi::Enum, Clone, Copy)]
pub enum XvMode {
    Dictation,
    Command,
    Auto,
}

#[uniffi::export(with_foreign)]
pub trait XvListener: Send + Sync {
    fn on_state_change(&self, state: XvState);
    fn on_speech_start(&self, t_audio_ms: u64);
    fn on_audio_level(&self, rms_db: f32, t_audio_ms: u64);
    fn on_partial(&self, stable: String, volatile: String, t_audio_ms: u64);
    fn on_final(&self, text: String, confidence: f32, duration_ms: u64);
    fn on_intent(&self, action: String, slots: HashMap<String, String>, confidence: f32);
    fn on_error(&self, code: XvErrorCode, message: String, recoverable: bool);
}

struct Inner {
    engine: Engine,
    session: Option<ListeningSession>,
    pending: Vec<f32>,
    frames_dropped: u64,
}

#[derive(uniffi::Object)]
pub struct XVoice {
    inner: Mutex<Inner>,
}

#[uniffi::export]
impl XVoice {
    #[uniffi::constructor]
    pub fn create(
        config: XvConfig,
        listener: std::sync::Arc<dyn XvListener>,
    ) -> Result<std::sync::Arc<Self>, XvError> {
        let tier = Tier::parse(&config.tier).map_err(|detail| XvError::Engine {
            code: "ModelMissing".into(),
            detail,
        })?;
        let engine_config = EngineConfig {
            model_dir: PathBuf::from(&config.model_dir),
            tier,
            quantized: config.quantized,
            hangover_ms: config.hangover_ms,
            post: PostConfig {
                fillers: config.remove_fillers,
                spoken_punctuation: config.spoken_punctuation,
                inverse_text_normalization: config.inverse_text_normalization,
                capitalization: config.capitalization,
                custom_vocabulary_enabled: true,
                custom_vocabulary: config.custom_vocabulary.clone(),
            },
            ..EngineConfig::default()
        };
        let callback_listener = listener.clone();
        let engine = Engine::create(
            engine_config,
            Box::new(move |event| dispatch(&callback_listener, event)),
        )
        .map_err(|(code, detail)| XvError::Engine {
            code: format!("{code:?}"),
            detail,
        })?;
        Ok(std::sync::Arc::new(Self {
            inner: Mutex::new(Inner {
                engine,
                session: None,
                pending: Vec::new(),
                frames_dropped: 0,
            }),
        }))
    }

    pub fn start_listening(&self) -> Result<(), XvError> {
        let mut inner = self.inner.lock().map_err(poisoned)?;
        if inner.session.is_some() {
            return Ok(());
        }
        let session = inner
            .engine
            .start_listening()
            .map_err(|(code, detail)| XvError::Engine {
                code: format!("{code:?}"),
                detail,
            })?;
        inner.session = Some(session);
        inner.pending.clear();
        Ok(())
    }

    pub fn push_frame(&self, samples: Vec<f32>) -> Result<(), XvError> {
        const FRAME: usize = xvoice_core::events::FRAME_SAMPLES;
        let mut inner = self.inner.lock().map_err(poisoned)?;
        inner.pending.extend_from_slice(&samples);
        while inner.pending.len() >= FRAME {
            let chunk: Vec<f32> = inner.pending.drain(..FRAME).collect();
            let frame = AudioFrame::from_slice(&chunk);
            let Some(mut session) = inner.session.take() else {
                return Ok(());
            };
            let result = inner.engine.push_frame(&mut session, &frame);
            inner.session = Some(session);
            result.map_err(|(code, detail)| XvError::Engine {
                code: format!("{code:?}"),
                detail,
            })?;
        }
        Ok(())
    }

    pub fn stop_listening(&self) -> Result<(), XvError> {
        let mut inner = self.inner.lock().map_err(poisoned)?;
        let Some(session) = inner.session.take() else {
            return Ok(());
        };
        let dropped = inner.frames_dropped;
        inner
            .engine
            .stop_listening(session, dropped)
            .map_err(|(code, detail)| XvError::Engine {
                code: format!("{code:?}"),
                detail,
            })
    }

    pub fn state(&self) -> XvState {
        self.inner
            .lock()
            .map(|inner| inner.engine.state().into())
            .unwrap_or(XvState::Error)
    }
}

fn poisoned<T>(_: std::sync::PoisonError<T>) -> XvError {
    XvError::Engine {
        code: "InferenceFailure".into(),
        detail: "engine lock poisoned".into(),
    }
}

fn dispatch(listener: &std::sync::Arc<dyn XvListener>, event: EngineEvent) {
    match event {
        EngineEvent::Ready => listener.on_state_change(XvState::Ready),
        EngineEvent::StateChange { state } => listener.on_state_change(state.into()),
        EngineEvent::SpeechStart { t_audio_ms } => listener.on_speech_start(t_audio_ms),
        EngineEvent::AudioLevel { rms_db, t_audio_ms } => {
            listener.on_audio_level(rms_db, t_audio_ms)
        }
        EngineEvent::Partial {
            stable,
            volatile,
            t_audio_ms,
        } => listener.on_partial(stable, volatile, t_audio_ms),
        EngineEvent::Final {
            text,
            confidence,
            duration_ms,
            ..
        } => listener.on_final(text, confidence, duration_ms),
        EngineEvent::SpeechEnd { .. } | EngineEvent::Metrics { .. } => {}
        EngineEvent::Error {
            code,
            message,
            recoverable,
        } => listener.on_error(code.into(), message, recoverable),
    }
}
