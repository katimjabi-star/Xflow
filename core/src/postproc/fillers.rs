use super::{PostProcessor, WordToken, split_word};

pub struct FillerRemover;

const ABSOLUTE_FILLERS: [&str; 4] = ["um", "uh", "erm", "hmm"];

impl PostProcessor for FillerRemover {
    fn process(&self, text: &str) -> String {
        text.split('\n')
            .map(clean_line)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn clean_line(line: &str) -> String {
    let tokens: Vec<WordToken> = line.split_whitespace().map(split_word).collect();
    let mut kept: Vec<WordToken> = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let lower = tokens[index].core.to_lowercase();
        if ABSOLUTE_FILLERS.contains(&lower.as_str()) {
            let at_end = index + 1 == tokens.len();
            absorb_removed_punctuation(&mut kept, &tokens[index], at_end);
            index += 1;
        } else if lower == "like" && is_repeated_like(&tokens, index) {
            index += 1;
        } else if lower == "like" && is_comma_bounded_like(&kept, &tokens[index]) {
            let at_end = index + 1 == tokens.len();
            absorb_removed_punctuation(&mut kept, &tokens[index], at_end);
            index += 1;
        } else if lower == "you" && is_you_know_filler(&kept, &tokens, index) {
            let at_end = index + 2 == tokens.len();
            let second = tokens[index + 1].clone();
            absorb_removed_punctuation(&mut kept, &second, at_end);
            index += 2;
        } else {
            kept.push(tokens[index].clone());
            index += 1;
        }
    }
    kept.iter()
        .map(WordToken::render)
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_repeated_like(tokens: &[WordToken], index: usize) -> bool {
    tokens[index].trailing.is_empty()
        && tokens
            .get(index + 1)
            .is_some_and(|next| next.core.eq_ignore_ascii_case("like"))
}

fn is_comma_bounded_like(kept: &[WordToken], token: &WordToken) -> bool {
    let boundary_before = kept.last().is_none_or(|prev| prev.trailing.ends_with(','));
    boundary_before && token.trailing.starts_with(',')
}

fn is_you_know_filler(kept: &[WordToken], tokens: &[WordToken], index: usize) -> bool {
    if !tokens[index].trailing.is_empty() {
        return false;
    }
    let Some(next) = tokens.get(index + 1) else {
        return false;
    };
    if !next.core.eq_ignore_ascii_case("know") {
        return false;
    }
    let boundary_before = kept
        .last()
        .is_none_or(|prev| prev.trailing.ends_with([',', '.', '!', '?', ';', ':']));
    let boundary_after = index + 2 == tokens.len() || !next.trailing.is_empty();
    let comma_anchor = kept.last().is_some_and(|prev| prev.trailing.ends_with(','))
        || next.trailing.starts_with(',');
    boundary_before && boundary_after && comma_anchor
}

fn absorb_removed_punctuation(kept: &mut [WordToken], removed: &WordToken, at_end: bool) {
    let sentence_marks: String = removed
        .trailing
        .chars()
        .filter(|c| matches!(c, '.' | '!' | '?'))
        .collect();
    if let Some(previous) = kept.last_mut() {
        if !sentence_marks.is_empty() {
            if previous.trailing.ends_with(',') {
                previous.trailing.pop();
            }
            previous.trailing.push_str(&sentence_marks);
        } else if (removed.trailing.contains(',') || at_end) && previous.trailing.ends_with(',') {
            previous.trailing.pop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &str) -> String {
        FillerRemover.process(text)
    }

    #[test]
    fn removes_absolute_fillers() {
        assert_eq!(clean("so um i was uh thinking"), "so i was thinking");
        assert_eq!(clean("erm that is hmm strange"), "that is strange");
        assert_eq!(clean("Um hello"), "hello");
        assert_eq!(clean("um uh well"), "well");
    }

    #[test]
    fn transfers_sentence_punctuation_from_removed_filler() {
        assert_eq!(clean("that is it um."), "that is it.");
        assert_eq!(clean("i was, um, thinking"), "i was thinking");
    }

    #[test]
    fn removes_comma_bounded_like() {
        assert_eq!(clean("it was, like, amazing"), "it was amazing");
        assert_eq!(clean("Like, i said so"), "i said so");
    }

    #[test]
    fn collapses_repeated_like() {
        assert_eq!(clean("she was like like so happy"), "she was like so happy");
        assert_eq!(clean("like like like this"), "like this");
    }

    #[test]
    fn keeps_content_like() {
        assert_eq!(clean("i like pizza"), "i like pizza");
        assert_eq!(clean("looks like rain"), "looks like rain");
        assert_eq!(clean("i like you know him"), "i like you know him");
    }

    #[test]
    fn removes_you_know_at_clause_boundaries() {
        assert_eq!(clean("you know, it works"), "it works");
        assert_eq!(clean("it works, you know"), "it works");
        assert_eq!(clean("it works, you know."), "it works.");
    }

    #[test]
    fn keeps_content_you_know() {
        assert_eq!(clean("do you know him"), "do you know him");
        assert_eq!(
            clean("the things you know matter"),
            "the things you know matter"
        );
    }
}
