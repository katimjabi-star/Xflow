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
        let mut text = String::new();
        for &id in ids {
            if id == self.start_id || id == self.eos_id {
                continue;
            }
            if let Some(token) = self.id_to_token.get(id as usize) {
                text.push_str(token);
            }
        }
        text.replace('\u{2581}', " ").trim().to_string()
    }
}
