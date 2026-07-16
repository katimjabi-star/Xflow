use super::PostProcessor;

pub struct Capitalizer;

impl PostProcessor for Capitalizer {
    fn process(&self, text: &str) -> String {
        let mut output = String::with_capacity(text.len());
        let mut capitalize_next = true;
        for c in text.chars() {
            if capitalize_next && c.is_alphabetic() {
                output.extend(c.to_uppercase());
                capitalize_next = false;
            } else {
                output.push(c);
            }
            if matches!(c, '.' | '!' | '?' | '\n') {
                capitalize_next = true;
            }
        }
        fix_standalone_i(&output)
    }
}

fn fix_standalone_i(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let chars: Vec<char> = text.chars().collect();
    for (index, &c) in chars.iter().enumerate() {
        if c == 'i' {
            let before_ok = index == 0 || !chars[index - 1].is_alphanumeric();
            let after = chars.get(index + 1);
            let after_ok = match after {
                None => true,
                Some('\'') => true,
                Some(next) => !next.is_alphanumeric(),
            };
            if before_ok && after_ok {
                result.push('I');
                continue;
            }
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(text: &str) -> String {
        Capitalizer.process(text)
    }

    #[test]
    fn capitalizes_sentence_starts() {
        assert_eq!(caps("hello there. how are you"), "Hello there. How are you");
        assert_eq!(caps("done! next item? sure"), "Done! Next item? Sure");
        assert_eq!(caps("first line\nsecond line"), "First line\nSecond line");
    }

    #[test]
    fn capitalizes_standalone_i() {
        assert_eq!(caps("i think i can"), "I think I can");
        assert_eq!(caps("i'm sure i'll go"), "I'm sure I'll go");
        assert_eq!(caps("this is it i said"), "This is it I said");
    }

    #[test]
    fn leaves_embedded_i_alone() {
        assert_eq!(caps("big fish"), "Big fish");
        assert_eq!(caps("wifi password"), "Wifi password");
    }
}
