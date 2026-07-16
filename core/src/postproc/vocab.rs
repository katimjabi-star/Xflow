use super::{PostProcessor, split_word};

pub struct VocabCorrector {
    entries: Vec<VocabEntry>,
}

struct VocabEntry {
    words: Vec<String>,
    rendered: String,
}

const PROTECTED_WORDS: &[&str] = &[
    "the",
    "be",
    "to",
    "of",
    "and",
    "a",
    "in",
    "that",
    "have",
    "it",
    "for",
    "not",
    "on",
    "with",
    "he",
    "as",
    "you",
    "do",
    "at",
    "this",
    "but",
    "his",
    "by",
    "from",
    "they",
    "we",
    "say",
    "her",
    "she",
    "or",
    "an",
    "will",
    "my",
    "one",
    "all",
    "would",
    "there",
    "their",
    "what",
    "so",
    "up",
    "out",
    "if",
    "about",
    "who",
    "get",
    "which",
    "go",
    "me",
    "when",
    "make",
    "can",
    "like",
    "time",
    "no",
    "just",
    "him",
    "know",
    "take",
    "people",
    "into",
    "year",
    "your",
    "good",
    "some",
    "could",
    "them",
    "see",
    "other",
    "than",
    "then",
    "now",
    "look",
    "only",
    "come",
    "its",
    "over",
    "think",
    "also",
    "back",
    "after",
    "use",
    "two",
    "how",
    "our",
    "work",
    "first",
    "well",
    "way",
    "even",
    "new",
    "want",
    "because",
    "any",
    "these",
    "give",
    "day",
    "most",
    "us",
    "is",
    "was",
    "are",
    "been",
    "has",
    "had",
    "were",
    "said",
    "did",
    "having",
    "may",
    "should",
    "very",
    "through",
    "where",
    "much",
    "before",
    "too",
    "same",
    "own",
    "while",
    "last",
    "might",
    "great",
    "old",
    "still",
    "every",
    "found",
    "those",
    "never",
    "under",
    "again",
    "left",
    "each",
    "right",
    "world",
    "life",
    "being",
    "down",
    "made",
    "little",
    "here",
    "thing",
    "things",
    "long",
    "place",
    "called",
    "asked",
    "house",
    "water",
    "three",
    "small",
    "night",
    "went",
    "light",
    "always",
    "away",
    "seemed",
    "something",
    "thought",
    "against",
    "young",
    "himself",
    "herself",
    "between",
    "another",
    "without",
    "around",
    "however",
    "nothing",
    "though",
    "morning",
    "moment",
    "enough",
    "words",
    "heard",
    "whole",
    "quite",
    "voice",
    "until",
    "since",
    "during",
    "better",
    "really",
    "almost",
    "began",
    "among",
    "often",
    "together",
    "shall",
    "toward",
    "given",
    "taken",
    "hands",
    "years",
    "point",
    "large",
    "answer",
    "person",
    "money",
    "story",
    "question",
    "second",
    "later",
    "knew",
    "least",
    "means",
];

impl VocabCorrector {
    pub fn new(vocabulary: Vec<String>) -> Self {
        let entries = vocabulary
            .into_iter()
            .filter(|entry| !entry.trim().is_empty())
            .map(|entry| VocabEntry {
                words: entry.split_whitespace().map(|w| w.to_lowercase()).collect(),
                rendered: entry.trim().to_string(),
            })
            .collect();
        Self { entries }
    }
}

impl PostProcessor for VocabCorrector {
    fn process(&self, text: &str) -> String {
        if self.entries.is_empty() {
            return text.to_string();
        }
        text.split('\n')
            .map(|line| self.correct_line(line))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

impl VocabCorrector {
    fn correct_line(&self, line: &str) -> String {
        let tokens: Vec<super::WordToken> = line.split_whitespace().map(split_word).collect();
        let lowered: Vec<String> = tokens.iter().map(|t| t.core.to_lowercase()).collect();
        let mut output: Vec<String> = Vec::new();
        let mut index = 0;
        while index < tokens.len() {
            if let Some((rendered, consumed)) = self.match_at(&lowered, index) {
                output.push(format!(
                    "{}{}{}",
                    tokens[index].leading,
                    rendered,
                    tokens[index + consumed - 1].trailing
                ));
                index += consumed;
            } else {
                output.push(tokens[index].render());
                index += 1;
            }
        }
        output.join(" ")
    }

    fn match_at(&self, words: &[String], index: usize) -> Option<(String, usize)> {
        for entry in &self.entries {
            let n = entry.words.len();
            if n == 0 || index + n > words.len() {
                continue;
            }
            if n == 1 {
                if single_word_matches(&entry.words[0], &words[index]) {
                    return Some((entry.rendered.clone(), 1));
                }
            } else {
                let window = &words[index..index + n];
                let all_close = window
                    .iter()
                    .zip(&entry.words)
                    .all(|(hyp, target)| hyp == target || damerau_levenshtein(hyp, target) <= 1);
                let anchored = window
                    .iter()
                    .zip(&entry.words)
                    .any(|(hyp, target)| hyp == target);
                if all_close && anchored {
                    return Some((entry.rendered.clone(), n));
                }
            }
        }
        None
    }
}

fn single_word_matches(target: &str, hypothesis: &str) -> bool {
    if hypothesis == target {
        return true;
    }
    if PROTECTED_WORDS.contains(&hypothesis) {
        return false;
    }
    if hypothesis.chars().count() < 5 {
        return false;
    }
    let distance = damerau_levenshtein(hypothesis, target);
    distance <= 2 && distance * 2 < hypothesis.chars().count()
}

fn damerau_levenshtein(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let (rows, cols) = (a.len() + 1, b.len() + 1);
    let mut matrix = vec![0usize; rows * cols];
    for i in 0..rows {
        matrix[i * cols] = i;
    }
    for (j, cell) in matrix.iter_mut().enumerate().take(cols) {
        *cell = j;
    }
    for i in 1..rows {
        for j in 1..cols {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (matrix[(i - 1) * cols + j] + 1)
                .min(matrix[i * cols + j - 1] + 1)
                .min(matrix[(i - 1) * cols + j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(matrix[(i - 2) * cols + j - 2] + 1);
            }
            matrix[i * cols + j] = best;
        }
    }
    matrix[rows * cols - 1]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn corrector(entries: &[&str]) -> VocabCorrector {
        VocabCorrector::new(entries.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn enforces_exact_casing() {
        let v = corrector(&["XVoice", "iPhone"]);
        assert_eq!(
            v.process("i use xvoice on my iphone"),
            "i use XVoice on my iPhone"
        );
    }

    #[test]
    fn corrects_near_misses() {
        let v = corrector(&["Claude", "Anthropic"]);
        assert_eq!(v.process("ask claud about it"), "ask Claude about it");
        assert_eq!(v.process("works at anthropc"), "works at Anthropic");
    }

    #[test]
    fn respects_distance_and_length_limits() {
        let v = corrector(&["Claude"]);
        assert_eq!(v.process("clad said hi"), "clad said hi");
        assert_eq!(v.process("cloud storage"), "Claude storage");
        assert_eq!(v.process("charlie was here"), "charlie was here");
    }

    #[test]
    fn never_rewrites_protected_words() {
        let v = corrector(&["thinks", "pointe", "questio"]);
        assert_eq!(
            v.process("i think about the point in question"),
            "i think about the point in question"
        );
    }

    #[test]
    fn multi_word_entries_match_with_anchor() {
        let v = corrector(&["Marina Mall"]);
        assert_eq!(v.process("go to marina mall now"), "go to Marina Mall now");
        assert_eq!(v.process("go to marine mall now"), "go to Marina Mall now");
        assert_eq!(v.process("go to marine hall now"), "go to marine hall now");
    }

    #[test]
    fn preserves_punctuation() {
        let v = corrector(&["Claude"]);
        assert_eq!(v.process("hello, claud!"), "hello, Claude!");
    }
}
