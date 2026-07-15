#![cfg(feature = "native-inference")]

use std::path::PathBuf;
use xvoice_core::asr::Moonshine;
use xvoice_core::vad::SileroVad;
use xvoice_core::wav;

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

#[test]
fn transcribes_real_clip_with_tiny_quantized() {
    let root = repo_root();
    let model_dir = root.join("models/tiny");
    let clip = root.join("harness/data/clean/1221-135767-0013.wav");
    if !model_dir.exists() || !clip.exists() {
        eprintln!("models or eval data missing; skipping");
        return;
    }
    let mut model = Moonshine::load(&model_dir, true, 4).unwrap();
    let samples = wav::read_mono_f32(&clip).ok().unwrap();
    let hyp = model.transcribe(&samples).unwrap();
    let lower = hyp.text.to_lowercase();
    assert!(
        lower.contains("iron hammer") && lower.contains("governor"),
        "unexpected transcription: {}",
        hyp.text
    );
    assert!(hyp.confidence > 0.5, "confidence {}", hyp.confidence);
}

#[test]
fn vad_scores_speech_higher_than_silence() {
    let root = repo_root();
    let vad_path = root.join("models/vad/silero_vad.onnx");
    let clip = root.join("harness/data/clean/1221-135767-0013.wav");
    if !vad_path.exists() || !clip.exists() {
        eprintln!("models or eval data missing; skipping");
        return;
    }
    let mut vad = SileroVad::load(&vad_path).unwrap();
    let silence = vec![0.0f32; 512 * 10];
    let silence_max = vad
        .feed(&silence)
        .unwrap()
        .into_iter()
        .fold(0.0f32, f32::max);
    vad.reset();
    let samples = wav::read_mono_f32(&clip).ok().unwrap();
    let speech_max = vad
        .feed(&samples[..512 * 40])
        .unwrap()
        .into_iter()
        .fold(0.0f32, f32::max);
    assert!(silence_max < 0.2, "silence prob {silence_max}");
    assert!(speech_max > 0.7, "speech prob {speech_max}");
}
