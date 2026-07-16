use super::{PostProcessor, WordToken, split_word};

pub struct InverseTextNormalizer;

impl PostProcessor for InverseTextNormalizer {
    fn process(&self, text: &str) -> String {
        text.split('\n')
            .map(normalize_line)
            .collect::<Vec<_>>()
            .join("\n")
    }
}

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

const SMALL_NUMBER_UNITS: [&str; 18] = [
    "minute", "minutes", "second", "seconds", "hour", "hours", "day", "days", "week", "weeks",
    "month", "months", "year", "years", "percent", "times", "cents", "cent",
];

struct NumberSpan {
    value: i64,
    ordinal: bool,
    words: usize,
}

fn unit_value(word: &str) -> Option<i64> {
    match word {
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        "six" => Some(6),
        "seven" => Some(7),
        "eight" => Some(8),
        "nine" => Some(9),
        _ => None,
    }
}

fn teen_value(word: &str) -> Option<i64> {
    match word {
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

fn tens_value(word: &str) -> Option<i64> {
    match word {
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

fn ordinal_value(word: &str) -> Option<i64> {
    match word {
        "first" => Some(1),
        "second" => Some(2),
        "third" => Some(3),
        "fourth" => Some(4),
        "fifth" => Some(5),
        "sixth" => Some(6),
        "seventh" => Some(7),
        "eighth" => Some(8),
        "ninth" => Some(9),
        "tenth" => Some(10),
        "eleventh" => Some(11),
        "twelfth" => Some(12),
        "thirteenth" => Some(13),
        "fourteenth" => Some(14),
        "fifteenth" => Some(15),
        "sixteenth" => Some(16),
        "seventeenth" => Some(17),
        "eighteenth" => Some(18),
        "nineteenth" => Some(19),
        "twentieth" => Some(20),
        "thirtieth" => Some(30),
        "fortieth" => Some(40),
        "fiftieth" => Some(50),
        "sixtieth" => Some(60),
        "seventieth" => Some(70),
        "eightieth" => Some(80),
        "ninetieth" => Some(90),
        "hundredth" => Some(100),
        _ => None,
    }
}

fn currency_symbol(word: &str) -> Option<(&'static str, bool)> {
    match word {
        "dollar" | "dollars" => Some(("$", true)),
        "euro" | "euros" => Some(("\u{20AC}", true)),
        "pound" | "pounds" => Some(("\u{00A3}", true)),
        "dirham" | "dirhams" => Some(("AED ", false)),
        _ => None,
    }
}

fn ordinal_suffix(value: i64) -> &'static str {
    match (value % 100, value % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    }
}

fn parse_number_span(words: &[String], start: usize) -> Option<NumberSpan> {
    let mut total = 0i64;
    let mut current = 0i64;
    let mut consumed = 0usize;
    let mut index = start;
    let mut after_scale = false;
    while index < words.len() {
        let word = words[index].as_str();
        if word == "a" && words.get(index + 1).map(String::as_str) == Some("hundred") {
            current = 1;
            index += 1;
            consumed += 1;
            continue;
        }
        if word == "and" && after_scale && consumed > 0 {
            let continues = words.get(index + 1).is_some_and(|next| {
                unit_value(next).is_some()
                    || teen_value(next).is_some()
                    || tens_value(next).is_some()
            });
            if continues {
                index += 1;
                consumed += 1;
                continue;
            }
            break;
        }
        if let Some(v) = tens_value(word) {
            if current % 100 != 0 && current % 100 < 100 && current % 10 != 0 {
                break;
            }
            if current % 100 >= 10 {
                break;
            }
            current += v;
        } else if let Some(v) = teen_value(word) {
            if current % 100 != 0 {
                break;
            }
            current += v;
        } else if let Some(v) = unit_value(word) {
            if current % 10 != 0 {
                break;
            }
            current += v;
        } else if word == "hundred" {
            if current == 0 || current > 9 {
                break;
            }
            current *= 100;
            after_scale = true;
            index += 1;
            consumed += 1;
            continue;
        } else if word == "thousand" {
            if current == 0 {
                break;
            }
            total += current * 1000;
            current = 0;
            after_scale = true;
            index += 1;
            consumed += 1;
            continue;
        } else if word == "million" {
            if current == 0 {
                break;
            }
            total += current * 1_000_000;
            current = 0;
            after_scale = true;
            index += 1;
            consumed += 1;
            continue;
        } else if let Some(v) = ordinal_value(word) {
            let compound_ok = current % 100 == 0 || (current % 100 % 10 == 0 && v < 10);
            if !compound_ok {
                break;
            }
            return Some(NumberSpan {
                value: total + current + v,
                ordinal: true,
                words: consumed + 1,
            });
        } else {
            break;
        }
        after_scale = false;
        index += 1;
        consumed += 1;
    }
    if consumed == 0 {
        return None;
    }
    Some(NumberSpan {
        value: total + current,
        ordinal: false,
        words: consumed,
    })
}

fn parse_minutes(words: &[String], start: usize) -> Option<(i64, usize)> {
    let first = words.get(start)?;
    if let Some(tens) = tens_value(first) {
        if let Some(unit) = words.get(start + 1).and_then(|w| unit_value(w)) {
            return Some((tens + unit, 2));
        }
        return Some((tens, 1));
    }
    if let Some(teen) = teen_value(first) {
        return Some((teen, 1));
    }
    if first == "oh"
        && let Some(unit) = words.get(start + 1).and_then(|w| unit_value(w))
    {
        return Some((unit, 2));
    }
    None
}

fn parse_hour(words: &[String], start: usize) -> Option<(i64, usize)> {
    let word = words.get(start)?;
    unit_value(word)
        .or_else(|| teen_value(word).filter(|v| *v <= 12))
        .map(|v| (v, 1))
}

enum Rewrite {
    Time { rendered: String, words: usize },
    Date { rendered: String, words: usize },
    Currency { rendered: String, words: usize },
    Number { span: NumberSpan },
}

fn try_time(words: &[String], index: usize) -> Option<Rewrite> {
    let (hour, hour_words) = parse_hour(words, index)?;
    let mut cursor = index + hour_words;
    let minutes = parse_minutes(words, cursor);
    if let Some((m, m_words)) = minutes
        && m < 60
    {
        cursor += m_words;
    }
    let suffix = words.get(cursor).map(String::as_str);
    match suffix {
        Some("am") | Some("pm") => {
            let meridiem = if suffix == Some("am") { "AM" } else { "PM" };
            let rendered = match minutes {
                Some((m, _)) if m < 60 => format!("{hour}:{m:02} {meridiem}"),
                _ => format!("{hour} {meridiem}"),
            };
            Some(Rewrite::Time {
                rendered,
                words: cursor + 1 - index,
            })
        }
        Some("o'clock") => {
            if minutes.is_some() {
                return None;
            }
            Some(Rewrite::Time {
                rendered: format!("{hour}:00"),
                words: cursor + 1 - index,
            })
        }
        _ => None,
    }
}

fn capitalize_month(month: &str) -> String {
    let mut chars = month.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn try_date(words: &[String], index: usize) -> Option<Rewrite> {
    let word = words.get(index)?.as_str();
    if MONTHS.contains(&word) {
        let span = parse_number_span(words, index + 1)?;
        if span.value >= 1 && span.value <= 31 {
            return Some(Rewrite::Date {
                rendered: format!("{} {}", capitalize_month(word), span.value),
                words: 1 + span.words,
            });
        }
        return None;
    }
    let offset = usize::from(word == "the");
    let span = parse_number_span(words, index + offset)?;
    if !span.ordinal || span.value < 1 || span.value > 31 {
        return None;
    }
    let of_index = index + offset + span.words;
    if words.get(of_index).map(String::as_str) != Some("of") {
        return None;
    }
    let month = words.get(of_index + 1)?.as_str();
    if !MONTHS.contains(&month) {
        return None;
    }
    Some(Rewrite::Date {
        rendered: format!("{} {}", capitalize_month(month), span.value),
        words: offset + span.words + 2,
    })
}

fn try_currency(words: &[String], index: usize) -> Option<Rewrite> {
    let span = parse_number_span(words, index)?;
    if span.ordinal {
        return None;
    }
    let unit_index = index + span.words;
    let (symbol, _) = currency_symbol(words.get(unit_index)?.as_str())?;
    let mut consumed = span.words + 1;
    let mut rendered = format!("{symbol}{}", span.value);
    if let Some(cents) = parse_number_span(words, unit_index + 1)
        && !cents.ordinal
        && cents.value < 100
        && cents.words <= 2
    {
        rendered = format!("{symbol}{}.{:02}", span.value, cents.value);
        consumed += cents.words;
    }
    Some(Rewrite::Currency {
        rendered,
        words: consumed,
    })
}

fn should_convert_plain(span: &NumberSpan, words: &[String], index: usize) -> bool {
    if span.words >= 2 {
        return true;
    }
    if span.value >= 10 && !span.ordinal {
        return true;
    }
    if span.ordinal {
        return false;
    }
    words
        .get(index + span.words)
        .is_some_and(|next| SMALL_NUMBER_UNITS.contains(&next.as_str()))
}

fn normalize_line(line: &str) -> String {
    let tokens: Vec<WordToken> = line.split_whitespace().map(split_word).collect();
    let words: Vec<String> = tokens.iter().map(|t| t.core.to_lowercase()).collect();
    let mut output: Vec<String> = Vec::new();
    let mut index = 0;
    while index < tokens.len() {
        let clean_run_len = words[index..]
            .iter()
            .zip(&tokens[index..])
            .take_while(|(_, t)| t.trailing.is_empty())
            .count()
            + 1;
        let window = &words[..(index + clean_run_len).min(words.len())];
        let rewrite = try_time(window, index)
            .or_else(|| try_date(window, index))
            .or_else(|| try_currency(window, index))
            .or_else(|| {
                parse_number_span(window, index).and_then(|span| {
                    should_convert_plain(&span, window, index).then_some(Rewrite::Number { span })
                })
            });
        match rewrite {
            Some(Rewrite::Time { rendered, words: n })
            | Some(Rewrite::Date { rendered, words: n })
            | Some(Rewrite::Currency { rendered, words: n }) => {
                output.push(format!(
                    "{}{}{}",
                    tokens[index].leading,
                    rendered,
                    tokens[index + n - 1].trailing
                ));
                index += n;
            }
            Some(Rewrite::Number { span }) => {
                let rendered = if span.ordinal {
                    format!("{}{}", span.value, ordinal_suffix(span.value))
                } else {
                    span.value.to_string()
                };
                output.push(format!(
                    "{}{}{}",
                    tokens[index].leading,
                    rendered,
                    tokens[index + span.words - 1].trailing
                ));
                index += span.words;
            }
            None => {
                output.push(tokens[index].render());
                index += 1;
            }
        }
    }
    output.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn itn(text: &str) -> String {
        InverseTextNormalizer.process(text)
    }

    #[test]
    fn converts_compound_numbers() {
        assert_eq!(itn("twenty three people"), "23 people");
        assert_eq!(itn("a hundred reasons"), "100 reasons");
        assert_eq!(itn("three hundred and five items"), "305 items");
        assert_eq!(itn("two thousand twenty six"), "2026");
        assert_eq!(itn("one million users"), "1000000 users");
    }

    #[test]
    fn converts_ordinals() {
        assert_eq!(itn("she finished twenty third"), "she finished 23rd");
        assert_eq!(itn("the thirty first floor"), "the 31st floor");
        assert_eq!(itn("twenty second attempt"), "22nd attempt");
    }

    #[test]
    fn converts_times() {
        assert_eq!(itn("seven thirty pm"), "7:30 PM");
        assert_eq!(itn("five forty five am"), "5:45 AM");
        assert_eq!(itn("nine o'clock"), "9:00");
        assert_eq!(itn("seven pm"), "7 PM");
        assert_eq!(itn("six fifteen pm"), "6:15 PM");
    }

    #[test]
    fn converts_dates() {
        assert_eq!(itn("july fifteenth"), "July 15");
        assert_eq!(itn("the third of may"), "May 3");
        assert_eq!(itn("december twenty fifth"), "December 25");
    }

    #[test]
    fn converts_currency() {
        assert_eq!(itn("five dollars"), "$5");
        assert_eq!(itn("twenty five euros fifty"), "\u{20AC}25.50");
        assert_eq!(itn("ten pounds"), "\u{00A3}10");
        assert_eq!(itn("fifty dirhams"), "AED 50");
    }

    #[test]
    fn small_numbers_need_unit_context() {
        assert_eq!(itn("five minutes left"), "5 minutes left");
        assert_eq!(itn("two hours later"), "2 hours later");
        assert_eq!(itn("one of the reasons"), "one of the reasons");
        assert_eq!(itn("no one knows"), "no one knows");
        assert_eq!(itn("two cups of flour"), "two cups of flour");
        assert_eq!(itn("the third of the group"), "the third of the group");
        assert_eq!(itn("may i help you"), "may i help you");
    }

    #[test]
    fn preserves_punctuation_on_spans() {
        assert_eq!(itn("we counted twenty three."), "we counted 23.");
        assert_eq!(
            itn("arrive at seven thirty pm, then eat"),
            "arrive at 7:30 PM, then eat"
        );
    }
}
