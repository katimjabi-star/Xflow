use super::{PostProcessor, WordToken, split_word};

pub struct SpokenPunctuation;

impl PostProcessor for SpokenPunctuation {
    fn process(&self, text: &str) -> String {
        let tokens: Vec<WordToken> = text.split_whitespace().map(split_word).collect();
        let mut output: Vec<WordToken> = Vec::new();
        let mut pending_open_quote = false;
        let mut index = 0;
        while index < tokens.len() {
            let first = tokens[index].core.to_lowercase();
            let second = tokens
                .get(index + 1)
                .map(|t| t.core.to_lowercase())
                .unwrap_or_default();
            let two_word = match (first.as_str(), second.as_str()) {
                ("full", "stop") => Some("."),
                ("question", "mark") => Some("?"),
                ("exclamation", "mark") | ("exclamation", "point") => Some("!"),
                ("new", "line") => Some("\n"),
                ("new", "paragraph") => Some("\n\n"),
                ("open", "quote") => Some("\u{201C}"),
                ("close", "quote") => Some("\u{201D}"),
                _ => None,
            };
            if let Some(mark) = two_word {
                attach(&mut output, mark, &mut pending_open_quote);
                index += 2;
                continue;
            }
            let one_word = match first.as_str() {
                "comma" => Some(","),
                "period" => Some("."),
                "colon" => Some(":"),
                "semicolon" => Some(";"),
                _ => None,
            };
            if let Some(mark) = one_word {
                attach(&mut output, mark, &mut pending_open_quote);
                index += 1;
                continue;
            }
            let mut token = tokens[index].clone();
            if pending_open_quote {
                token.leading = format!("\u{201C}{}", token.leading);
                pending_open_quote = false;
            }
            output.push(token);
            index += 1;
        }
        render(&output)
    }
}

fn attach(output: &mut Vec<WordToken>, mark: &str, pending_open_quote: &mut bool) {
    if mark == "\u{201C}" {
        *pending_open_quote = true;
        return;
    }
    match output.last_mut() {
        Some(previous) => previous.trailing.push_str(mark),
        None => output.push(WordToken {
            leading: String::new(),
            core: String::new(),
            trailing: mark.to_string(),
        }),
    }
}

fn render(tokens: &[WordToken]) -> String {
    let mut text = String::new();
    for token in tokens {
        let rendered = token.render();
        if !text.is_empty() && !text.ends_with('\n') {
            text.push(' ');
        }
        text.push_str(&rendered);
        while text.ends_with("\n ") {
            text.truncate(text.len() - 1);
        }
    }
    let mut cleaned = String::with_capacity(text.len());
    let mut previous_newline = false;
    for c in text.chars() {
        if c == '\n' {
            while cleaned.ends_with(' ') {
                cleaned.pop();
            }
            previous_newline = true;
            cleaned.push(c);
        } else if previous_newline && c == ' ' {
            continue;
        } else {
            previous_newline = false;
            cleaned.push(c);
        }
    }
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn punct(text: &str) -> String {
        SpokenPunctuation.process(text)
    }

    #[test]
    fn converts_single_word_commands() {
        assert_eq!(punct("hello comma world"), "hello, world");
        assert_eq!(punct("done period"), "done.");
        assert_eq!(
            punct("two items colon apples semicolon pears"),
            "two items: apples; pears"
        );
    }

    #[test]
    fn converts_two_word_commands() {
        assert_eq!(punct("really question mark"), "really?");
        assert_eq!(punct("wow exclamation mark"), "wow!");
        assert_eq!(punct("wow exclamation point"), "wow!");
        assert_eq!(punct("stop full stop"), "stop.");
    }

    #[test]
    fn new_line_and_paragraph() {
        assert_eq!(
            punct("first item new line second item"),
            "first item\nsecond item"
        );
        assert_eq!(punct("intro new paragraph body"), "intro\n\nbody");
    }

    #[test]
    fn quotes_wrap_words() {
        assert_eq!(
            punct("she said open quote hello close quote"),
            "she said \u{201C}hello\u{201D}"
        );
    }

    #[test]
    fn keeps_content_words() {
        assert_eq!(punct("the newline character"), "the newline character");
        assert_eq!(punct("a question was asked"), "a question was asked");
        assert_eq!(punct("open the door"), "open the door");
    }
}
