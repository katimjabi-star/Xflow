use crate::asr::{AsrBackend, Moonshine, StreamingAsr};
use crate::audio::AudioFrame;
use crate::audio::agc::AutoGain;
use crate::audio::preroll::PrerollBuffer;
use crate::audio::ring::FrameConsumer;
use crate::events::{EngineEvent, ErrorCode, FRAME_MS, SAMPLE_RATE, State};
use crate::postproc::{PostConfig, PostPipeline};
use crate::vad::{EndpointEvent, Endpointer, SileroVad};
use std::path::PathBuf;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;

const PARTIAL_INTERVAL_MS: u64 = 320;
const LEVEL_INTERVAL_MS: u64 = 100;

#[derive(Clone)]
pub struct EngineConfig {
    pub model_dir: PathBuf,
    pub tier: Tier,
    pub quantized: bool,
    pub hangover_ms: u64,
    pub post: PostConfig,
    pub threads: usize,
    pub auto_gain: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tier {
    Tiny,
    Base,
    Accurate,
}

impl Tier {
    pub fn dir_name(&self) -> &'static str {
        match self {
            Tier::Tiny => "tiny",
            Tier::Base => "base",
            Tier::Accurate => "accurate",
        }
    }

    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "tiny" => Ok(Tier::Tiny),
            "base" => Ok(Tier::Base),
            "accurate" => Ok(Tier::Accurate),
            other => Err(format!("unknown tier '{other}'")),
        }
    }
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            model_dir: PathBuf::from("models"),
            tier: Tier::Tiny,
            quantized: true,
            hangover_ms: 600,
            post: PostConfig::default(),
            threads: num_threads(),
            auto_gain: true,
        }
    }
}

fn num_threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(4)
}

pub struct ListeningSession {
    endpointer: Endpointer,
    preroll: PrerollBuffer,
    stream: StreamingAsr,
    agc: Option<AutoGain>,
    clock_ms: u64,
    last_level_ms: u64,
    last_partial_ms: u64,
    speech_start_ms: u64,
}

pub struct Engine {
    state: State,
    config: EngineConfig,
    vad: SileroVad,
    asr: AsrBackend,
    post: PostPipeline,
    events: mpsc::Sender<EngineEvent>,
    dispatch_worker: Option<JoinHandle<()>>,
}

impl Engine {
    pub fn create(
        config: EngineConfig,
        callback: Box<dyn FnMut(EngineEvent) + Send>,
    ) -> Result<Self, (ErrorCode, String)> {
        let (sender, receiver) = mpsc::channel::<EngineEvent>();
        let mut callback = callback;
        let dispatch_worker = std::thread::spawn(move || {
            while let Ok(event) = receiver.recv() {
                callback(event);
            }
        });

        let vad_path = config.model_dir.join("vad").join("silero_vad.onnx");
        let tier_dir = config.model_dir.join(config.tier.dir_name());
        let marker = match config.tier {
            Tier::Accurate => tier_dir.join("encoder-model.int8.onnx"),
            _ => tier_dir.join("tokenizer.json"),
        };
        for required in [&vad_path, &marker] {
            if !required.exists() {
                return Err((
                    ErrorCode::ModelMissing,
                    format!("missing {}", required.display()),
                ));
            }
        }
        let vad = SileroVad::load(&vad_path).map_err(|m| (ErrorCode::ModelCorrupt, m))?;
        let asr = match config.tier {
            Tier::Accurate => AsrBackend::Parakeet(
                crate::parakeet::Parakeet::load(&tier_dir, config.threads)
                    .map_err(|m| (ErrorCode::ModelCorrupt, m))?,
            ),
            _ => AsrBackend::Moonshine(
                Moonshine::load(&tier_dir, config.quantized, config.threads)
                    .map_err(|m| (ErrorCode::ModelCorrupt, m))?,
            ),
        };
        let post = PostPipeline::new(config.post.clone());

        sender.send(EngineEvent::Ready).ok();
        Ok(Self {
            state: State::Ready,
            config,
            vad,
            asr,
            post,
            events: sender,
            dispatch_worker: Some(dispatch_worker),
        })
    }

    pub fn state(&self) -> State {
        self.state
    }

    fn set_state(&mut self, next: State) {
        if self.state != next {
            self.state = next;
            self.events
                .send(EngineEvent::StateChange { state: next })
                .ok();
        }
    }

    pub fn start_listening(&mut self) -> Result<ListeningSession, (ErrorCode, String)> {
        if self.state != State::Ready {
            return Err((
                ErrorCode::InferenceFailure,
                format!("cannot start listening from state {:?}", self.state),
            ));
        }
        self.set_state(State::Listening);
        self.vad.reset();
        Ok(ListeningSession {
            endpointer: Endpointer::new(self.config.hangover_ms),
            preroll: PrerollBuffer::new(SAMPLE_RATE),
            stream: StreamingAsr::new(),
            agc: self.config.auto_gain.then(AutoGain::new),
            clock_ms: 0,
            last_level_ms: 0,
            last_partial_ms: 0,
            speech_start_ms: 0,
        })
    }

    pub fn push_frame(
        &mut self,
        session: &mut ListeningSession,
        frame: &AudioFrame,
    ) -> Result<(), (ErrorCode, String)> {
        let mut frame = frame.clone();
        if let Some(agc) = session.agc.as_mut() {
            agc.process(&mut frame.samples[..]);
        }
        let frame = &frame;
        session.clock_ms += FRAME_MS;
        let clock_ms = session.clock_ms;
        if clock_ms.saturating_sub(session.last_level_ms) >= LEVEL_INTERVAL_MS {
            session.last_level_ms = clock_ms;
            self.events
                .send(EngineEvent::AudioLevel {
                    rms_db: frame.rms_db(),
                    t_audio_ms: clock_ms,
                })
                .ok();
        }

        if session.endpointer.in_speech() {
            session.stream.append(&frame.samples[..]);
        } else {
            session.preroll.push(&frame.samples[..]);
        }

        let probs = self
            .vad
            .feed(&frame.samples[..])
            .map_err(|m| (ErrorCode::InferenceFailure, m))?;
        for prob in probs {
            match session.endpointer.feed(prob) {
                Some(EndpointEvent::Onset { at_ms }) => {
                    session.speech_start_ms = at_ms.min(clock_ms);
                    session.last_partial_ms = clock_ms.saturating_sub(PARTIAL_INTERVAL_MS);
                    let preroll_audio = session.preroll.drain();
                    session.stream.begin(preroll_audio);
                    self.events
                        .send(EngineEvent::SpeechStart {
                            t_audio_ms: session.speech_start_ms,
                        })
                        .ok();
                }
                Some(EndpointEvent::Offset { at_ms, reason }) => {
                    self.events
                        .send(EngineEvent::SpeechEnd {
                            reason: reason.as_str().to_string(),
                            t_audio_ms: at_ms.min(clock_ms),
                        })
                        .ok();
                    self.finalize_utterance(
                        &mut session.stream,
                        session.speech_start_ms,
                        clock_ms,
                    )?;
                }
                None => {}
            }
        }

        if session.endpointer.in_speech()
            && clock_ms.saturating_sub(session.last_partial_ms) >= PARTIAL_INTERVAL_MS
        {
            session.last_partial_ms = clock_ms;
            let (stable, volatile) = session
                .stream
                .partial(&mut self.asr)
                .map_err(|m| (ErrorCode::InferenceFailure, m))?;
            if !(stable.is_empty() && volatile.is_empty()) {
                self.events
                    .send(EngineEvent::Partial {
                        stable,
                        volatile,
                        t_audio_ms: clock_ms,
                    })
                    .ok();
            }
        }
        Ok(())
    }

    pub fn stop_listening(
        &mut self,
        mut session: ListeningSession,
        frames_dropped: u64,
    ) -> Result<(), (ErrorCode, String)> {
        if session.endpointer.in_speech() {
            self.events
                .send(EngineEvent::SpeechEnd {
                    reason: "eos".to_string(),
                    t_audio_ms: session.clock_ms,
                })
                .ok();
            self.finalize_utterance(
                &mut session.stream,
                session.speech_start_ms,
                session.clock_ms,
            )?;
        }
        self.events
            .send(EngineEvent::Metrics { frames_dropped })
            .ok();
        self.set_state(State::Ready);
        Ok(())
    }

    pub fn run_stream(&mut self, mut frames: FrameConsumer) -> Result<(), (ErrorCode, String)> {
        let mut session = self.start_listening()?;
        loop {
            let frame = match frames.pop_blocking(Duration::from_millis(250)) {
                Some(frame) => frame,
                None => {
                    if frames.is_source_done() {
                        break;
                    }
                    continue;
                }
            };
            self.push_frame(&mut session, &frame)?;
        }
        let frames_dropped = frames.frames_dropped();
        self.stop_listening(session, frames_dropped)
    }

    fn finalize_utterance(
        &mut self,
        stream: &mut StreamingAsr,
        speech_start_ms: u64,
        clock_ms: u64,
    ) -> Result<(), (ErrorCode, String)> {
        self.set_state(State::Processing);
        let min_utterance_ms = 250;
        if stream.duration_ms() < min_utterance_ms {
            stream.take_audio();
            self.set_state(State::Listening);
            return Ok(());
        }
        let hyp = stream
            .finalize(&mut self.asr)
            .map_err(|m| (ErrorCode::InferenceFailure, m))?;
        let text = self.post.apply(&hyp.text);
        self.events
            .send(EngineEvent::Final {
                text,
                confidence: hyp.confidence,
                duration_ms: clock_ms.saturating_sub(speech_start_ms),
                t_audio_ms: clock_ms,
            })
            .ok();
        self.set_state(State::Listening);
        Ok(())
    }

    pub fn emit_error(&mut self, code: ErrorCode, message: String, recoverable: bool) {
        self.events
            .send(EngineEvent::Error {
                code,
                message,
                recoverable,
            })
            .ok();
        if !recoverable {
            self.set_state(State::Error);
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let (sender, _) = mpsc::channel();
        drop(std::mem::replace(&mut self.events, sender));
        if let Some(worker) = self.dispatch_worker.take() {
            worker.join().ok();
        }
    }
}
