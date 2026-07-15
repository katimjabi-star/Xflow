use std::collections::BTreeSet;

use crate::manifest::{Manifest, SlotType, ValidationError};

pub(crate) fn validate(manifest: &Manifest) -> Vec<ValidationError> {
    let mut errors = Vec::new();
    if manifest.app_id.trim().is_empty() {
        errors.push(error("app_id", "must not be empty"));
    }
    if manifest.version.trim().is_empty() {
        errors.push(error("version", "must not be empty"));
    }
    if manifest.actions.is_empty() {
        errors.push(error("actions", "at least one action required"));
    }
    let mut seen_names = BTreeSet::new();
    for (i, action) in manifest.actions.iter().enumerate() {
        if !is_snake_case(&action.name) {
            errors.push(error(
                &format!("actions[{i}].name"),
                &format!("action name '{}' must be snake_case", action.name),
            ));
        } else if !seen_names.insert(action.name.clone()) {
            errors.push(error(
                &format!("actions[{i}].name"),
                &format!("duplicate action name '{}'", action.name),
            ));
        }
        for (j, slot) in action.slots.iter().enumerate() {
            if let SlotType::Unknown(unknown) = &slot.slot_type {
                errors.push(error(
                    &format!("actions[{i}].slots[{j}].type"),
                    &format!("unknown type '{unknown}'"),
                ));
            }
        }
        if action.examples.len() < 3 {
            errors.push(error(
                &format!("actions[{i}].examples"),
                "at least 3 examples required",
            ));
        }
        let declared: BTreeSet<&str> = action.slots.iter().map(|slot| slot.name.as_str()).collect();
        let mut used: BTreeSet<String> = BTreeSet::new();
        for (j, example) in action.examples.iter().enumerate() {
            for placeholder in placeholders(example) {
                if declared.contains(placeholder.as_str()) {
                    used.insert(placeholder);
                } else {
                    errors.push(error(
                        &format!("actions[{i}].examples[{j}]"),
                        &format!("unknown placeholder '{{{placeholder}}}'"),
                    ));
                }
            }
        }
        for (j, slot) in action.slots.iter().enumerate() {
            if slot.required && !used.contains(&slot.name) {
                errors.push(error(
                    &format!("actions[{i}].slots[{j}]"),
                    &format!("required slot '{}' missing from all examples", slot.name),
                ));
            }
        }
    }
    errors
}

fn error(path: &str, message: &str) -> ValidationError {
    ValidationError {
        path: path.to_string(),
        message: message.to_string(),
    }
}

pub(crate) fn placeholders(example: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = example;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) => {
                found.push(after[..end].to_string());
                rest = &after[end + 1..];
            }
            None => break,
        }
    }
    found
}

fn is_snake_case(name: &str) -> bool {
    !name.is_empty()
        && name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        && !name.ends_with('_')
        && !name.contains("__")
}

#[cfg(test)]
mod tests {
    use crate::Manifest;

    const DEMO: &str = include_str!("../examples/demo_manifest.json");
    const SLOT: &str = r#"{"name":"target","type":"string","required":true}"#;
    const EXAMPLES: &str = r#""open {target} now","launch {target}","show {target}""#;

    fn action(name: &str, slots: &str, examples: &str) -> String {
        format!(
            r#"{{"name":"{name}","description":"d","slots":[{slots}],"examples":[{examples}],"intent_uri":"app://x"}}"#
        )
    }

    fn manifest(app_id: &str, version: &str, actions: &str) -> String {
        format!(r#"{{"app_id":"{app_id}","version":"{version}","actions":[{actions}]}}"#)
    }

    fn errors_for(json: &str) -> Vec<String> {
        Manifest::parse(json)
            .unwrap_err()
            .iter()
            .map(|e| e.to_string())
            .collect()
    }

    #[test]
    fn accepts_demo_manifest() {
        assert!(Manifest::parse(DEMO).is_ok());
    }

    #[test]
    fn rejects_empty_app_id() {
        let json = manifest("", "1.0", &action("open_app", SLOT, EXAMPLES));
        assert!(errors_for(&json).contains(&"app_id: must not be empty".to_string()));
    }

    #[test]
    fn rejects_empty_version() {
        let json = manifest("com.test", "", &action("open_app", SLOT, EXAMPLES));
        assert!(errors_for(&json).contains(&"version: must not be empty".to_string()));
    }

    #[test]
    fn rejects_missing_actions() {
        let json = r#"{"app_id":"com.test","version":"1.0","actions":[]}"#;
        assert!(errors_for(json).contains(&"actions: at least one action required".to_string()));
    }

    #[test]
    fn rejects_too_few_examples() {
        let json = manifest(
            "com.test",
            "1.0",
            &action("open_app", SLOT, r#""open {target}","launch {target}""#),
        );
        assert!(
            errors_for(&json)
                .contains(&"actions[0].examples: at least 3 examples required".to_string())
        );
    }

    #[test]
    fn rejects_unknown_slot_type() {
        let slots = r#"{"name":"target","type":"string","required":true},{"name":"count","type":"foo","required":false}"#;
        let json = manifest("com.test", "1.0", &action("open_app", slots, EXAMPLES));
        assert!(
            errors_for(&json).contains(&"actions[0].slots[1].type: unknown type 'foo'".to_string())
        );
    }

    #[test]
    fn rejects_unknown_placeholder() {
        let json = manifest(
            "com.test",
            "1.0",
            &action(
                "open_app",
                SLOT,
                r#""open {target}","launch {target}","show {widget}""#,
            ),
        );
        assert!(
            errors_for(&json)
                .contains(&"actions[0].examples[2]: unknown placeholder '{widget}'".to_string())
        );
    }

    #[test]
    fn rejects_required_slot_absent_from_examples() {
        let json = manifest(
            "com.test",
            "1.0",
            &action("open_app", SLOT, r#""open it","launch it","show it""#),
        );
        assert!(errors_for(&json).contains(
            &"actions[0].slots[0]: required slot 'target' missing from all examples".to_string()
        ));
    }

    #[test]
    fn rejects_duplicate_action_names() {
        let actions = format!(
            "{},{}",
            action("open_app", SLOT, EXAMPLES),
            action("open_app", SLOT, EXAMPLES)
        );
        let json = manifest("com.test", "1.0", &actions);
        assert!(
            errors_for(&json)
                .contains(&"actions[1].name: duplicate action name 'open_app'".to_string())
        );
    }

    #[test]
    fn rejects_non_snake_case_name() {
        let json = manifest("com.test", "1.0", &action("OpenApp", SLOT, EXAMPLES));
        assert!(
            errors_for(&json)
                .contains(&"actions[0].name: action name 'OpenApp' must be snake_case".to_string())
        );
    }
}
