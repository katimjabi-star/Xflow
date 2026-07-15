const CONTRACTIONS: [(&str, [&str; 2]); 5] = [
    ("what's", ["what", "is"]),
    ("where's", ["where", "is"]),
    ("when's", ["when", "is"]),
    ("who's", ["who", "is"]),
    ("how's", ["how", "is"]),
];

fn small_number(token: &str) -> Option<u32> {
    match token {
        "zero" => Some(0),
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        "ten" => Some(10),
        "eleven" => Some(11),
        "twelve" => Some(12),
        "thirteen" => Some(13),
        "fourteen" => Some(14),
        "fifteen" => Some(15),
        "sixteen" => Some(16),
        "seventeen" => Some(17),
        "eighteen" => Some(18),
        "nineteen" => Some(19),
        _ => None,
    }
}

fn tens_number(token: &str) -> Option<u32> {
    match token {
        "twenty" => Some(20),
        "thirty" => Some(30),
        "forty" => Some(40),
        "fifty" => Some(50),
        "sixty" => Some(60),
        "seventy" => Some(70),
        "eighty" => Some(80),
        "ninety" => Some(90),
        _ => None,
    }
}

fn unit_number(token: &str) -> Option<u32> {
    small_number(token).filter(|value| (1..=9).contains(value))
}

pub(crate) fn normalize(text: &str) -> Vec<String> {
    let lowered = text.to_lowercase();
    let cleaned: String = lowered
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '\'' {
                c
            } else {
                ' '
            }
        })
        .collect();
    let mut words: Vec<&str> = Vec::new();
    for raw in cleaned.split_whitespace() {
        let token = raw.trim_matches('\'');
        if token.is_empty() {
            continue;
        }
        match CONTRACTIONS.iter().find(|(short, _)| *short == token) {
            Some((_, expansion)) => words.extend(expansion),
            None => words.push(token),
        }
    }
    let mut tokens = Vec::new();
    let mut index = 0;
    while index < words.len() {
        if let Some(tens) = tens_number(words[index]) {
            if let Some(unit) = words.get(index + 1).copied().and_then(unit_number) {
                tokens.push((tens + unit).to_string());
                index += 2;
                continue;
            }
            tokens.push(tens.to_string());
        } else if let Some(value) = small_number(words[index]) {
            tokens.push(value.to_string());
        } else {
            tokens.push(words[index].to_string());
        }
        index += 1;
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn merges_tens_and_units() {
        assert_eq!(normalize("twenty three"), vec!["23"]);
        assert_eq!(normalize("forty five seconds"), vec!["45", "seconds"]);
    }

    #[test]
    fn keeps_unit_then_tens_separate() {
        assert_eq!(normalize("six thirty"), vec!["6", "30"]);
        assert_eq!(normalize("five forty five am"), vec!["5", "45", "am"]);
    }

    #[test]
    fn converts_simple_number_words() {
        assert_eq!(normalize("ten minutes"), vec!["10", "minutes"]);
        assert_eq!(normalize("ninety seconds"), vec!["90", "seconds"]);
    }

    #[test]
    fn lowercases_and_strips_punctuation_keeping_apostrophes() {
        assert_eq!(normalize("Hello, World!"), vec!["hello", "world"]);
        assert_eq!(normalize("grandma's house."), vec!["grandma's", "house"]);
        assert_eq!(normalize("nine o'clock"), vec!["9", "o'clock"]);
    }

    #[test]
    fn expands_interrogative_contractions() {
        assert_eq!(
            normalize("What's the weather"),
            vec!["what", "is", "the", "weather"]
        );
    }
}
