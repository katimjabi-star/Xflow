use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::manifest::Manifest;
use crate::normalize::normalize;

const THRESHOLD: f32 = 0.7;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct IntentMatch {
    pub action: String,
    pub slots: BTreeMap<String, String>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Command,
    Auto,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RouteOutcome {
    Intent(IntentMatch),
    NoMatch,
    Dictation(String),
}

#[derive(Debug, Clone)]
enum Tok {
    Literal(String),
    Slot(String),
}

struct Template {
    action: String,
    tokens: Vec<Tok>,
    literal_count: usize,
    required: BTreeSet<String>,
}

pub struct Router {
    templates: Vec<Template>,
}

impl Router {
    pub fn new(manifest: &Manifest) -> Router {
        let mut templates = Vec::new();
        for action in &manifest.actions {
            let required: BTreeSet<String> = action
                .slots
                .iter()
                .filter(|slot| slot.required)
                .map(|slot| slot.name.clone())
                .collect();
            for example in &action.examples {
                let tokens = parse_example(example);
                let literal_count = tokens
                    .iter()
                    .filter(|token| matches!(token, Tok::Literal(_)))
                    .count();
                templates.push(Template {
                    action: action.name.clone(),
                    tokens,
                    literal_count,
                    required: required.clone(),
                });
            }
        }
        Router { templates }
    }

    pub fn route(&self, text: &str) -> Option<IntentMatch> {
        let input = normalize(text);
        if input.is_empty() {
            return None;
        }
        let mut best: Option<IntentMatch> = None;
        for template in &self.templates {
            if let Some((confidence, slots)) = best_alignment(template, &input)
                && best.as_ref().is_none_or(|b| confidence > b.confidence)
            {
                best = Some(IntentMatch {
                    action: template.action.clone(),
                    slots,
                    confidence,
                });
            }
        }
        best.filter(|intent| intent.confidence >= THRESHOLD)
    }

    pub fn route_with_mode(&self, text: &str, mode: Mode) -> RouteOutcome {
        match self.route(text) {
            Some(intent) => RouteOutcome::Intent(intent),
            None => match mode {
                Mode::Command => RouteOutcome::NoMatch,
                Mode::Auto => RouteOutcome::Dictation(text.to_string()),
            },
        }
    }
}

fn parse_example(example: &str) -> Vec<Tok> {
    let mut tokens = Vec::new();
    let mut rest = example;
    loop {
        match rest.find('{') {
            Some(start) => {
                push_literals(&rest[..start], &mut tokens);
                let after = &rest[start + 1..];
                match after.find('}') {
                    Some(end) => {
                        tokens.push(Tok::Slot(after[..end].to_string()));
                        rest = &after[end + 1..];
                    }
                    None => {
                        push_literals(after, &mut tokens);
                        return tokens;
                    }
                }
            }
            None => {
                push_literals(rest, &mut tokens);
                return tokens;
            }
        }
    }
}

fn push_literals(text: &str, tokens: &mut Vec<Tok>) {
    for word in normalize(text) {
        tokens.push(Tok::Literal(word));
    }
}

struct Alignment<'a> {
    tokens: &'a [Tok],
    input: &'a [String],
    literal_count: usize,
    required: &'a BTreeSet<String>,
    suffix_literals: Vec<usize>,
}

type Candidate = (f32, Vec<(String, String)>);

fn best_alignment(
    template: &Template,
    input: &[String],
) -> Option<(f32, BTreeMap<String, String>)> {
    let mut suffix_literals = vec![0usize; template.tokens.len() + 1];
    for idx in (0..template.tokens.len()).rev() {
        suffix_literals[idx] =
            suffix_literals[idx + 1] + usize::from(matches!(template.tokens[idx], Tok::Literal(_)));
    }
    let ctx = Alignment {
        tokens: &template.tokens,
        input,
        literal_count: template.literal_count,
        required: &template.required,
        suffix_literals,
    };
    let mut best: Option<Candidate> = None;
    descend(&ctx, 0, 0, 0, 0, &mut Vec::new(), &mut best);
    best.map(|(score, captures)| (score, captures.into_iter().collect()))
}

fn descend(
    ctx: &Alignment,
    t: usize,
    i: usize,
    matched: usize,
    insertions: usize,
    captures: &mut Vec<(String, String)>,
    best: &mut Option<Candidate>,
) {
    if let Some((best_score, _)) = best {
        let reachable = literal_fraction(
            matched + ctx.suffix_literals[t],
            ctx.literal_count,
            insertions,
        );
        if reachable <= *best_score {
            return;
        }
    }
    if t == ctx.tokens.len() {
        let total_insertions = insertions + ctx.input.len() - i;
        let score = literal_fraction(matched, ctx.literal_count, total_insertions)
            * required_fraction(ctx.required, captures);
        if best.as_ref().is_none_or(|(existing, _)| score > *existing) {
            *best = Some((score, captures.clone()));
        }
        return;
    }
    match &ctx.tokens[t] {
        Tok::Literal(word) => {
            if i < ctx.input.len() && ctx.input[i] == *word {
                descend(ctx, t + 1, i + 1, matched + 1, insertions, captures, best);
            }
            if i < ctx.input.len() {
                descend(ctx, t, i + 1, matched, insertions + 1, captures, best);
            }
            descend(ctx, t + 1, i, matched, insertions, captures, best);
        }
        Tok::Slot(name) => {
            for take in 1..=ctx.input.len().saturating_sub(i) {
                captures.push((name.clone(), ctx.input[i..i + take].join(" ")));
                descend(ctx, t + 1, i + take, matched, insertions, captures, best);
                captures.pop();
            }
            descend(ctx, t + 1, i, matched, insertions, captures, best);
        }
    }
}

fn literal_fraction(matched: usize, total_literals: usize, insertions: usize) -> f32 {
    if total_literals + insertions == 0 {
        return 1.0;
    }
    matched as f32 / (total_literals + insertions) as f32
}

fn required_fraction(required: &BTreeSet<String>, captures: &[(String, String)]) -> f32 {
    if required.is_empty() {
        return 1.0;
    }
    let filled = required
        .iter()
        .filter(|name| captures.iter().any(|(captured, _)| captured == *name))
        .count();
    filled as f32 / required.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Manifest;

    const DEMO: &str = include_str!("../examples/demo_manifest.json");

    fn router() -> Router {
        Router::new(&Manifest::parse(DEMO).unwrap())
    }

    fn slot(intent: &IntentMatch, name: &str) -> String {
        intent.slots.get(name).cloned().unwrap_or_default()
    }

    #[test]
    fn matches_simple_navigation() {
        let intent = router().route("navigate to marina mall").unwrap();
        assert_eq!(intent.action, "navigate_to");
        assert_eq!(slot(&intent, "location"), "marina mall");
        assert!(intent.confidence >= 0.7);
    }

    #[test]
    fn matches_multi_slot_message() {
        let intent = router()
            .route("send a message to ali saying i will be late")
            .unwrap();
        assert_eq!(intent.action, "send_message");
        assert_eq!(slot(&intent, "contact"), "ali");
        assert_eq!(slot(&intent, "message"), "i will be late");
    }

    #[test]
    fn adjacent_slots_capture_minimal_first() {
        let intent = router().route("text mom happy birthday").unwrap();
        assert_eq!(intent.action, "send_message");
        assert_eq!(slot(&intent, "contact"), "mom");
        assert_eq!(slot(&intent, "message"), "happy birthday");
    }

    #[test]
    fn normalizes_compound_number_words() {
        let intent = router()
            .route("navigate to twenty three baker street")
            .unwrap();
        assert_eq!(intent.action, "navigate_to");
        assert_eq!(slot(&intent, "location"), "23 baker street");
    }

    #[test]
    fn normalizes_simple_number_words() {
        let intent = router().route("set a timer for ten minutes").unwrap();
        assert_eq!(intent.action, "set_timer");
        assert_eq!(slot(&intent, "duration"), "10 minutes");
    }

    #[test]
    fn interior_slot_respects_trailing_literal() {
        let intent = router().route("start a five minute timer").unwrap();
        assert_eq!(intent.action, "set_timer");
        assert_eq!(slot(&intent, "duration"), "5 minute");
    }

    #[test]
    fn ignores_case_and_punctuation() {
        let intent = router().route("Navigate to Marina Mall!").unwrap();
        assert_eq!(intent.action, "navigate_to");
        assert_eq!(slot(&intent, "location"), "marina mall");
    }

    #[test]
    fn preserves_apostrophes_in_slots() {
        let intent = router().route("take me to grandma's house").unwrap();
        assert_eq!(intent.action, "navigate_to");
        assert_eq!(slot(&intent, "location"), "grandma's house");
    }

    #[test]
    fn expands_contractions_before_matching() {
        let intent = router().route("what's the weather in tokyo").unwrap();
        assert_eq!(intent.action, "check_weather");
        assert_eq!(slot(&intent, "location"), "tokyo");
    }

    #[test]
    fn trailing_extra_words_fold_into_slot() {
        let intent = router().route("call sarah please").unwrap();
        assert_eq!(intent.action, "call_contact");
        assert_eq!(slot(&intent, "contact"), "sarah please");
    }

    #[test]
    fn rejects_dictation() {
        assert!(
            router()
                .route("the quarterly report shows steady growth across all regions")
                .is_none()
        );
        assert!(
            router()
                .route("please remember that the deadline was extended to friday")
                .is_none()
        );
    }

    #[test]
    fn rejects_sub_threshold_literal_overlap() {
        assert!(router().route("please call mom right now").is_none());
    }

    #[test]
    fn rejects_sub_threshold_required_slot_fill() {
        let json = r#"{"app_id":"t","version":"1","actions":[{
            "name": "set_pref",
            "description": "d",
            "slots": [
                {"name": "key", "type": "string", "required": true},
                {"name": "value", "type": "string", "required": true}
            ],
            "examples": ["set {key} to {value}", "change {key} to {value}", "update {key}"],
            "intent_uri": "app://p"
        }]}"#;
        let router = Router::new(&Manifest::parse(json).unwrap());
        assert!(router.route("update volume").is_none());
        let full = router.route("set volume to high").unwrap();
        assert_eq!(full.action, "set_pref");
        assert!(full.confidence >= 0.7);
    }

    #[test]
    fn prefers_best_scoring_action() {
        let intent = router().route("take a note buy milk and eggs").unwrap();
        assert_eq!(intent.action, "create_note");
        assert_eq!(slot(&intent, "text"), "buy milk and eggs");
    }

    #[test]
    fn command_mode_reports_no_match() {
        let outcome = router().route_with_mode("the garden needs watering", Mode::Command);
        assert_eq!(outcome, RouteOutcome::NoMatch);
    }

    #[test]
    fn auto_mode_falls_back_to_dictation() {
        let outcome = router().route_with_mode("the garden needs watering", Mode::Auto);
        assert_eq!(
            outcome,
            RouteOutcome::Dictation("the garden needs watering".to_string())
        );
    }

    #[test]
    fn auto_mode_prefers_intent() {
        match router().route_with_mode("call mom", Mode::Auto) {
            RouteOutcome::Intent(intent) => assert_eq!(intent.action, "call_contact"),
            other => panic!("expected intent, got {other:?}"),
        }
    }
}
