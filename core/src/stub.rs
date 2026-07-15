use crate::events::{EngineEvent, ErrorCode, FRAME_MS, FRAME_SAMPLES};
use crate::wav::{self, WavError};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

const STUB_WORDS: [&str; 8] = [
    "the", "quick", "brown", "fox", "jumps", "over", "lazy", "dogs",
];
const ONSET_FRAMES: usize = 3;
const SPEECH_RMS: f32 = 1e-3;
const PARTIAL_INTERVAL_MS: u64 = 320;

pub fn run(path: &Path, realtime: bool, mut emit: impl FnMut(EngineEvent)) {
    emit(EngineEvent::Ready);
    let samples = match wav::read_mono_f32(path) {
        Ok(s) => s,
        Err(WavError::Unreadable(m)) | Err(WavError::Unsupported(m)) => {
            emit(EngineEvent::Error {
                code: ErrorCode::ModelCorrupt,
                message: m,
                recoverable: true,
            });
            emit(EngineEvent::Metrics { frames_dropped: 0 });
            return;
        }
    };
    let start = Instant::now();
    let mut consecutive_speech = 0usize;
    let mut onset_ms: Option<u64> = None;
    let mut last_partial_ms = 0u64;
    let mut word_count = 0usize;

    for (i, frame) in samples.chunks(FRAME_SAMPLES).enumerate() {
        let t_audio_ms = i as u64 * FRAME_MS;
        if realtime {
            let target = Duration::from_millis(t_audio_ms);
            let elapsed = start.elapsed();
            if target > elapsed {
                thread::sleep(target - elapsed);
            }
        }
        let rms = (frame.iter().map(|s| s * s).sum::<f32>() / frame.len() as f32).sqrt();
        let rms_db = 20.0 * rms.max(1e-9).log10();
        if i % 2 == 0 {
            emit(EngineEvent::AudioLevel { rms_db, t_audio_ms });
        }
        if rms > SPEECH_RMS {
            consecutive_speech += 1;
            if consecutive_speech == ONSET_FRAMES && onset_ms.is_none() {
                let t = t_audio_ms.saturating_sub((ONSET_FRAMES as u64 - 1) * FRAME_MS);
                onset_ms = Some(t);
                last_partial_ms = t;
                emit(EngineEvent::SpeechStart { t_audio_ms: t });
            }
        } else {
            consecutive_speech = 0;
        }
        if onset_ms.is_some() && t_audio_ms.saturating_sub(last_partial_ms) >= PARTIAL_INTERVAL_MS {
            last_partial_ms = t_audio_ms;
            word_count += 1;
            let words: Vec<&str> = (0..word_count)
                .map(|w| STUB_WORDS[w % STUB_WORDS.len()])
                .collect();
            let (stable, volatile) = words.split_at(words.len().saturating_sub(1));
            emit(EngineEvent::Partial {
                stable: stable.join(" "),
                volatile: volatile.join(" "),
                t_audio_ms,
            });
        }
    }

    let total_ms = (samples.len() / FRAME_SAMPLES) as u64 * FRAME_MS;
    if let Some(t0) = onset_ms {
        emit(EngineEvent::SpeechEnd {
            reason: "eos".into(),
            t_audio_ms: total_ms,
        });
        let words: Vec<&str> = (0..word_count.max(1))
            .map(|w| STUB_WORDS[w % STUB_WORDS.len()])
            .collect();
        emit(EngineEvent::Final {
            text: words.join(" "),
            confidence: 0.5,
            duration_ms: total_ms - t0,
            t_audio_ms: total_ms,
        });
    }
    emit(EngineEvent::Metrics { frames_dropped: 0 });
}
