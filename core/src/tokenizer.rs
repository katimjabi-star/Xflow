use serde_json::Value;
use std::path::Path;

pub struct Tokenizer {
    id_to_token: Vec<String>,
    pub start_id: i64,
    pub eos_id: i64,
}

impl Tokenizer {
    pub fn from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::from_json(&raw)
    }

    pub fn from_json(raw: &str) -> Result<Self, String> {
        let json: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let vocab = json["model"]["vocab"]
            .as_object()
            .ok_or("tokenizer.json missing model.vocab")?;
        let mut max_id = 0usize;
        for id in vocab.values() {
            max_id = max_id.max(id.as_u64().unwrap_or(0) as usize);
        }
        let added = json["added_tokens"].as_array();
        if let Some(entries) = added {
            for entry in entries {
                max_id = max_id.max(entry["id"].as_u64().unwrap_or(0) as usize);
            }
        }
        let mut id_to_token = vec![String::new(); max_id + 1];
        for (token, id) in vocab {
            id_to_token[id.as_u64().unwrap_or(0) as usize] = token.clone();
        }
        let mut start_id = 1i64;
        let mut eos_id = 2i64;
        if let Some(entries) = added {
            for entry in entries {
                let id = entry["id"].as_u64().unwrap_or(0) as usize;
                let content = entry["content"].as_str().unwrap_or("");
                id_to_token[id] = content.to_string();
                match content {
                    "<s>" => start_id = id as i64,
                    "</s>" => eos_id = id as i64,
                    _ => {}
                }
            }
        }
        Ok(Self {
            id_to_token,
            start_id,
            eos_id,
        })
    }

    pub fn decode(&self, ids: &[i64]) -> String {
        let mut bytes: Vec<u8> = Vec::new();
        for &id in ids {
            if id == self.start_id || id == self.eos_id {
                continue;
            }
            if let Some(token) = self.id_to_token.get(id as usize) {
                match byte_fallback_value(token) {
                    Some(byte) => bytes.push(byte),
                    None => bytes.extend_from_slice(token.as_bytes()),
                }
            }
        }
        String::from_utf8_lossy(&bytes)
            .replace('\u{2581}', " ")
            .trim()
            .to_string()
    }
}

fn byte_fallback_value(token: &str) -> Option<u8> {
    let hex = token.strip_prefix("<0x")?.strip_suffix('>')?;
    if hex.len() != 2 {
        return None;
    }
    u8::from_str_radix(hex, 16).ok()
}
