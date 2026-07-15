use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    #[serde(default)]
    pub app_id: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub actions: Vec<Action>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Action {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub slots: Vec<Slot>,
    #[serde(default)]
    pub examples: Vec<String>,
    #[serde(default)]
    pub intent_uri: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Slot {
    #[serde(default)]
    pub name: String,
    #[serde(rename = "type", default)]
    pub slot_type: SlotType,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum SlotType {
    #[default]
    String,
    Number,
    Contact,
    Location,
    Datetime,
    Unknown(String),
}

impl From<String> for SlotType {
    fn from(value: String) -> Self {
        match value.as_str() {
            "string" => SlotType::String,
            "number" => SlotType::Number,
            "contact" => SlotType::Contact,
            "location" => SlotType::Location,
            "datetime" => SlotType::Datetime,
            _ => SlotType::Unknown(value),
        }
    }
}

impl From<SlotType> for String {
    fn from(value: SlotType) -> Self {
        value.semantic_name().to_string()
    }
}

impl SlotType {
    pub fn json_type(&self) -> &'static str {
        match self {
            SlotType::Number => "number",
            _ => "string",
        }
    }

    pub fn semantic_name(&self) -> &str {
        match self {
            SlotType::String => "string",
            SlotType::Number => "number",
            SlotType::Contact => "contact",
            SlotType::Location => "location",
            SlotType::Datetime => "datetime",
            SlotType::Unknown(unknown) => unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for ValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Manifest, Vec<ValidationError>> {
        let manifest: Manifest = serde_json::from_str(json).map_err(|error| {
            vec![ValidationError {
                path: "manifest".to_string(),
                message: error.to_string(),
            }]
        })?;
        let errors = crate::validate::validate(&manifest);
        if errors.is_empty() {
            Ok(manifest)
        } else {
            Err(errors)
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    #[test]
    fn reports_json_error_with_manifest_path() {
        let errors = Manifest::parse("{not json").unwrap_err();
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].path, "manifest");
    }

    #[test]
    fn parses_and_ignores_signature_field() {
        let json = r#"{
            "app_id": "com.test",
            "version": "1.0",
            "signature": {"alg": "ed25519", "sig": "abc123"},
            "actions": [{
                "name": "open_app",
                "description": "open an app",
                "slots": [{"name": "target", "type": "string", "required": true}],
                "examples": ["open {target}", "launch {target}", "show {target}"],
                "intent_uri": "app://open"
            }]
        }"#;
        let manifest = Manifest::parse(json).unwrap();
        assert!(manifest.signature.is_some());
    }
}
