#![cfg(feature = "native-inference")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use xvoice_core::audio::AudioSource;
use xvoice_core::audio::file_source::FileSource;
use xvoice_core::engine::{Engine, EngineConfig, Tier};
use xvoice_core::events::{EngineEvent, State};

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn engine_transcribes_silence_padded_clip_end_to_end() {
    let root = repo_root();
    let model_dir = root.join("models");
    let clip_dir = root.join("harness/data/silence_padded");
    if !model_dir.join("tiny").exists() || !clip_dir.exists() {
        eprintln!("models or eval data missing; skipping");
        return;
    }
    let clip = std::fs::read_dir(&clip_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "wav"))
        .unwrap();

    let events: Arc<Mutex<Vec<EngineEvent>>> = Arc::new(Mutex::new(Vec::new()));
    let sink = events.clone();
    let config = EngineConfig {
        model_dir,
        tier: Tier::Tiny,
        ..EngineConfig::default()
    };
    let mut engine = Engine::create(
        config,
        Box::new(move |event| {
            sink.lock().unwrap().push(event);
        }),
    )
    .map_err(|(c, m)| format!("{c:?}: {m}"))
    .unwrap();

    let mut source = FileSource::new(clip, false);
    let frames = source.frames();
    source.start().unwrap();
    engine
        .run_stream(frames)
        .map_err(|(c, m)| format!("{c:?}: {m}"))
        .unwrap();
    source.stop();
    drop(engine);

    let events = events.lock().unwrap();
    let mut saw_speech_start = false;
    let mut partial_count = 0usize;
    let mut final_text = String::new();
    let mut states = Vec::new();
    for event in events.iter() {
        match event {
            EngineEvent::SpeechStart { t_audio_ms } => {
                saw_speech_start = true;
                assert!(
                    *t_audio_ms >= 500,
                    "onset {t_audio_ms} inside leading silence"
                );
            }
            EngineEvent::Partial { .. } => partial_count += 1,
            EngineEvent::Final {
                text, confidence, ..
            } => {
                final_text = text.clone();
                assert!(*confidence > 0.3);
            }
            EngineEvent::StateChange { state } => states.push(*state),
            _ => {}
        }
    }
    assert!(saw_speech_start, "no speech start");
    assert!(partial_count >= 2, "only {partial_count} partials");
    assert!(
        final_text.split_whitespace().count() >= 5,
        "final: {final_text}"
    );
    assert!(states.contains(&State::Listening) && states.contains(&State::Processing));
}
