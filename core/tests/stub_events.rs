use std::path::PathBuf;
use xvoice_core::events::{EngineEvent, SAMPLE_RATE};
use xvoice_core::{stub, wav};

fn write_test_wav(name: &str, samples: &[f32]) -> PathBuf {
    let path = std::env::temp_dir().join(name);
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 32,
        sample_format: hound::SampleFormat::Float,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for s in samples {
        writer.write_sample(*s).unwrap();
    }
    writer.finalize().unwrap();
    path
}

fn tone_with_leading_silence() -> Vec<f32> {
    let silence = vec![0.0f32; SAMPLE_RATE as usize];
    let tone: Vec<f32> = (0..SAMPLE_RATE as usize * 3)
        .map(|i| (i as f32 * 0.05).sin() * 0.3)
        .collect();
    [silence, tone].concat()
}

fn collect(path: &PathBuf) -> Vec<EngineEvent> {
    let mut events = Vec::new();
    stub::run(path, false, |e| events.push(e));
    events
}

#[test]
fn emits_lifecycle_in_order() {
    let path = write_test_wav("xvoice_lifecycle.wav", &tone_with_leading_silence());
    let events = collect(&path);
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| match e {
            EngineEvent::Ready => "ready",
            EngineEvent::SpeechStart { .. } => "speech_start",
            EngineEvent::Partial { .. } => "partial",
            EngineEvent::Final { .. } => "final",
            EngineEvent::SpeechEnd { .. } => "speech_end",
            EngineEvent::AudioLevel { .. } => "level",
            EngineEvent::Error { .. } => "error",
            EngineEvent::Metrics { .. } => "metrics",
            EngineEvent::StateChange { .. } => "state",
        })
        .collect();
    assert_eq!(kinds[0], "ready");
    let onset = kinds.iter().position(|k| *k == "speech_start").unwrap();
    let partial = kinds.iter().position(|k| *k == "partial").unwrap();
    let end = kinds.iter().position(|k| *k == "speech_end").unwrap();
    let fin = kinds.iter().position(|k| *k == "final").unwrap();
    assert!(onset < partial && partial < end && end < fin);
    assert_eq!(kinds.last().unwrap(), &"metrics");
    assert!(!kinds.contains(&"error"));
}

#[test]
fn onset_respects_leading_silence() {
    let path = write_test_wav("xvoice_onset.wav", &tone_with_leading_silence());
    let events = collect(&path);
    let onset = events
        .iter()
        .find_map(|e| match e {
            EngineEvent::SpeechStart { t_audio_ms } => Some(*t_audio_ms),
            _ => None,
        })
        .unwrap();
    assert!(
        onset >= 900,
        "onset {onset} should land after ~1 s of silence"
    );
}

#[test]
fn corrupt_input_reports_error_without_panic() {
    let path = std::env::temp_dir().join("xvoice_corrupt.wav");
    std::fs::write(&path, b"RIFFgarbage").unwrap();
    let events = collect(&path);
    assert!(events.iter().any(|e| matches!(
        e,
        EngineEvent::Error {
            recoverable: true,
            ..
        }
    )));
}

#[test]
fn stereo_int16_downmixes() {
    let path = std::env::temp_dir().join("xvoice_stereo.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(&path, spec).unwrap();
    for _ in 0..SAMPLE_RATE {
        writer.write_sample(16384i16).unwrap();
        writer.write_sample(-16384i16).unwrap();
    }
    writer.finalize().unwrap();
    let samples = wav::read_mono_f32(&path).ok().unwrap();
    assert_eq!(samples.len(), SAMPLE_RATE as usize);
    assert!(samples.iter().all(|s| s.abs() < 1e-4));
}
