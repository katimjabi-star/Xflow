use serde_json::{Map, Value, json};

use crate::manifest::Manifest;

pub fn export_tools(manifest: &Manifest) -> Value {
    Value::Array(
        manifest
            .actions
            .iter()
            .map(|action| {
                let mut properties = Map::new();
                for slot in &action.slots {
                    properties.insert(
                        slot.name.clone(),
                        json!({
                            "type": slot.slot_type.json_type(),
                            "description": slot.slot_type.semantic_name()
                        }),
                    );
                }
                let required: Vec<Value> = action
                    .slots
                    .iter()
                    .filter(|slot| slot.required)
                    .map(|slot| Value::String(slot.name.clone()))
                    .collect();
                json!({
                    "name": action.name,
                    "description": action.description,
                    "input_schema": {
                        "type": "object",
                        "properties": properties,
                        "required": required
                    }
                })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::export_tools;
    use crate::Manifest;

    const DEMO: &str = include_str!("../examples/demo_manifest.json");

    #[test]
    fn exports_one_tool_per_action() {
        let manifest = Manifest::parse(DEMO).unwrap();
        let tools = export_tools(&manifest);
        let list = tools.as_array().unwrap();
        assert_eq!(list.len(), manifest.actions.len());
        let first = &list[0];
        assert_eq!(first["name"], "navigate_to");
        assert_eq!(
            first["description"],
            "Start turn-by-turn navigation to a destination"
        );
        assert_eq!(first["input_schema"]["type"], "object");
        assert_eq!(
            first["input_schema"]["properties"]["location"]["type"],
            "string"
        );
        assert_eq!(
            first["input_schema"]["properties"]["location"]["description"],
            "location"
        );
        assert_eq!(first["input_schema"]["required"][0], "location");
    }

    #[test]
    fn maps_semantic_types_to_json_schema_types() {
        let json = r#"{"app_id":"t","version":"1","actions":[{
            "name": "set_volume",
            "description": "set the volume",
            "slots": [
                {"name": "level", "type": "number", "required": true},
                {"name": "when", "type": "datetime", "required": false},
                {"name": "who", "type": "contact", "required": false}
            ],
            "examples": ["set volume to {level}", "volume {level} at {when}", "volume {level} for {who}"],
            "intent_uri": "app://v"
        }]}"#;
        let manifest = Manifest::parse(json).unwrap();
        let tools = export_tools(&manifest);
        let schema = &tools[0]["input_schema"];
        assert_eq!(schema["properties"]["level"]["type"], "number");
        assert_eq!(schema["properties"]["level"]["description"], "number");
        assert_eq!(schema["properties"]["when"]["type"], "string");
        assert_eq!(schema["properties"]["when"]["description"], "datetime");
        assert_eq!(schema["properties"]["who"]["type"], "string");
        assert_eq!(schema["properties"]["who"]["description"], "contact");
        assert_eq!(schema["required"].as_array().unwrap().len(), 1);
        assert_eq!(schema["required"][0], "level");
    }

    #[test]
    fn omits_optional_slots_from_required() {
        let manifest = Manifest::parse(DEMO).unwrap();
        let tools = export_tools(&manifest);
        let weather = tools
            .as_array()
            .unwrap()
            .iter()
            .find(|tool| tool["name"] == "check_weather")
            .unwrap();
        assert!(
            weather["input_schema"]["required"]
                .as_array()
                .unwrap()
                .is_empty()
        );
    }
}
