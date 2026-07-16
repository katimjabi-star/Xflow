use std::path::PathBuf;
use xvoice_core::tokenizer::Tokenizer;

fn tiny_tokenizer() -> Option<Tokenizer> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models/tiny/tokenizer.json");
    if !path.exists() {
        eprintln!("tokenizer missing; skipping");
        return None;
    }
    Some(Tokenizer::from_file(&path).unwrap())
}

fn id_of(tokenizer: &Tokenizer, token: &str) -> Option<i64> {
    (0..40000i64).find(|&i| {
        let decoded = tokenizer.decode(&[i]);
        decoded == token
    })
}

#[test]
fn byte_fallback_tokens_decode_to_utf8() {
    let Some(tokenizer) = tiny_tokenizer() else {
        return;
    };
    let raw = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models/tiny/tokenizer.json"),
    )
    .unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let vocab = json["model"]["vocab"].as_object().unwrap();
    let byte_e2 = vocab.get("<0xE2>").and_then(|v| v.as_i64());
    let byte_99 = vocab.get("<0x99>").and_then(|v| v.as_i64());
    let byte_aa = vocab.get("<0xAA>").and_then(|v| v.as_i64());
    let (Some(e2), Some(n99), Some(aa)) = (byte_e2, byte_99, byte_aa) else {
        eprintln!("byte tokens not in vocab; skipping");
        return;
    };
    assert_eq!(tokenizer.decode(&[e2, n99, aa]), "\u{266A}");
    let _ = id_of;
}

#[test]
fn invalid_byte_sequence_is_lossy_not_panicking() {
    let Some(tokenizer) = tiny_tokenizer() else {
        return;
    };
    let raw = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../models/tiny/tokenizer.json"),
    )
    .unwrap();
    let json: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let vocab = json["model"]["vocab"].as_object().unwrap();
    let Some(e2) = vocab.get("<0xE2>").and_then(|v| v.as_i64()) else {
        return;
    };
    let text = tokenizer.decode(&[e2]);
    assert_eq!(text, "\u{FFFD}");
}
