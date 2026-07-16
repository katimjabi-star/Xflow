use serde::Serialize;
use wasm_bindgen::prelude::*;
use xvoice_core::endpoint::{EndpointEvent, Endpointer, OffsetReason};
use xvoice_core::postproc::{PostConfig, PostPipeline};
use xvoice_core::tokenizer::Tokenizer;

#[derive(Serialize)]
struct JsEndpointEvent {
    kind: String,
    at_ms: u64,
    reason: Option<String>,
}

#[wasm_bindgen]
pub struct WasmEndpointer {
    inner: Endpointer,
}

#[wasm_bindgen]
impl WasmEndpointer {
    #[wasm_bindgen(constructor)]
    pub fn new(hangover_ms: u32) -> Self {
        Self {
            inner: Endpointer::new(hangover_ms as u64),
        }
    }

    pub fn reset(&mut self) {
        self.inner.reset();
    }

    pub fn in_speech(&self) -> bool {
        self.inner.in_speech()
    }

    pub fn feed(&mut self, prob: f32) -> JsValue {
        match self.inner.feed(prob) {
            None => JsValue::NULL,
            Some(EndpointEvent::Onset { at_ms }) => {
                serde_wasm_bindgen::to_value(&JsEndpointEvent {
                    kind: "onset".into(),
                    at_ms,
                    reason: None,
                })
                .unwrap_or(JsValue::NULL)
            }
            Some(EndpointEvent::Offset { at_ms, reason }) => {
                serde_wasm_bindgen::to_value(&JsEndpointEvent {
                    kind: "offset".into(),
                    at_ms,
                    reason: Some(offset_reason(reason)),
                })
                .unwrap_or(JsValue::NULL)
            }
        }
    }
}

fn offset_reason(reason: OffsetReason) -> String {
    reason.as_str().to_string()
}

#[wasm_bindgen]
pub struct WasmTokenizer {
    inner: Tokenizer,
}

#[wasm_bindgen]
impl WasmTokenizer {
    #[wasm_bindgen(constructor)]
    pub fn new(tokenizer_json: &str) -> Result<WasmTokenizer, JsError> {
        Tokenizer::from_json(tokenizer_json)
            .map(|inner| Self { inner })
            .map_err(|message| JsError::new(&message))
    }

    pub fn start_id(&self) -> i64 {
        self.inner.start_id
    }

    pub fn eos_id(&self) -> i64 {
        self.inner.eos_id
    }

    pub fn decode(&self, ids: &[i64]) -> String {
        self.inner.decode(ids)
    }
}

#[wasm_bindgen]
pub struct WasmPostPipeline {
    inner: PostPipeline,
}

#[wasm_bindgen]
impl WasmPostPipeline {
    #[wasm_bindgen(constructor)]
    pub fn new(
        fillers: bool,
        spoken_punctuation: bool,
        inverse_text_normalization: bool,
        capitalization: bool,
        custom_vocabulary: Vec<String>,
    ) -> Self {
        Self {
            inner: PostPipeline::new(PostConfig {
                fillers,
                spoken_punctuation,
                inverse_text_normalization,
                capitalization,
                custom_vocabulary_enabled: true,
                custom_vocabulary,
            }),
        }
    }

    pub fn apply(&self, text: &str) -> String {
        self.inner.apply(text)
    }

    pub fn set_custom_vocabulary(&mut self, words: Vec<String>) {
        self.inner.set_custom_vocabulary(words);
    }
}

#[wasm_bindgen]
pub struct WasmStabilizer {
    previous: Vec<i64>,
}

#[derive(Serialize)]
struct StablePartial {
    stable_count: usize,
}

#[wasm_bindgen]
impl WasmStabilizer {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            previous: Vec::new(),
        }
    }

    pub fn reset(&mut self) {
        self.previous.clear();
    }

    pub fn stable_prefix_len(&mut self, ids: &[i64]) -> usize {
        let shared = self
            .previous
            .iter()
            .zip(ids.iter())
            .take_while(|(a, b)| a == b)
            .count();
        self.previous = ids.to_vec();
        shared.min(ids.len())
    }
}

impl Default for WasmStabilizer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Serialize)]
struct JsIntentMatch {
    action: String,
    slots: std::collections::BTreeMap<String, String>,
    confidence: f32,
}

#[wasm_bindgen]
pub struct WasmRouter {
    inner: xvoice_registry::Router,
}

#[wasm_bindgen]
impl WasmRouter {
    #[wasm_bindgen(constructor)]
    pub fn new(manifest_json: &str) -> Result<WasmRouter, JsError> {
        let manifest = xvoice_registry::Manifest::parse(manifest_json).map_err(|errors| {
            let joined = errors
                .iter()
                .map(|e| format!("{}: {}", e.path, e.message))
                .collect::<Vec<_>>()
                .join("; ");
            JsError::new(&joined)
        })?;
        Ok(Self {
            inner: xvoice_registry::Router::new(&manifest),
        })
    }

    pub fn route(&self, text: &str) -> JsValue {
        match self.inner.route(text) {
            None => JsValue::NULL,
            Some(m) => serde_wasm_bindgen::to_value(&JsIntentMatch {
                action: m.action,
                slots: m.slots,
                confidence: m.confidence,
            })
            .unwrap_or(JsValue::NULL),
        }
    }
}
