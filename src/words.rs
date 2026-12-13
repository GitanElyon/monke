//! Word supply for the typing test: monkeytype's English word lists.

/// The lists embedded from `assets/data`, sorted by size after parsing —
/// the default (first) is always the smallest.
/// Each entry is `(display name, JSON source)`.
const SOURCES: &[(&str, &str)] = &[
    ("english", include_str!("../assets/data/english.json")),
    ("english_1k", include_str!("../assets/data/english_1k.json")),
    ("english_5k", include_str!("../assets/data/english_5k.json")),
    (
        "english_10k",
        include_str!("../assets/data/english_10k.json"),
    ),
    (
        "english_25k",
        include_str!("../assets/data/english_25k.json"),
    ),
];

/// One parsed word list.
struct WordList {
    name: &'static str,
    words: Vec<&'static str>,
}

/// All available word lists with the currently selected one.
pub struct WordLists {
    /// Ordered by size, smallest first; index 0 is the default.
    lists: Vec<WordList>,
    selected: usize,
}

impl WordLists {
    pub fn new() -> Self {
        let mut lists: Vec<WordList> = SOURCES
            .iter()
            .map(|&(name, json)| WordList {
                name,
                words: parse_words(json),
            })
            .collect();
        lists.sort_by_key(|list| list.words.len());

        assert!(
            !lists.is_empty() && lists.iter().all(|list| !list.words.is_empty()),
            "word lists must be non-empty"
        );
        Self { lists, selected: 0 }
    }

    /// Name of the selected list, e.g. `"english_1k"`.
    pub fn name(&self) -> &'static str {
        self.lists[self.selected].name
    }

    /// Move to the next (`true`) or previous list, wrapping around.
    /// Returns whether the selection changed.
    pub fn cycle(&mut self, next: bool) -> bool {
        let len = self.lists.len();
        if len <= 1 {
            return false;
        }
        self.selected = if next {
            (self.selected + 1) % len
        } else {
            (self.selected + len - 1) % len
        };
        true
    }

    /// A random word from the selected list.
    pub fn word(&self) -> &'static str {
        let words = &self.lists[self.selected].words;
        words[fastrand::usize(..words.len())]
    }

    /// Generate `count` test words, applying monkeytype's punctuation and
    /// numbers transforms when enabled.
    pub fn words(&self, count: usize, punctuation: bool, numbers: bool) -> Vec<String> {
        let mut generated = Vec::with_capacity(count);
        let mut previous: Option<String> = None;

        for index in 0..count {
            let raw = self.word();
            let mut word = if punctuation {
                punctuate_word(previous.as_deref(), raw, index, count)
            } else {
                // Like monkeytype, words are lowercased without punctuation.
                raw.to_lowercase()
            };
            if numbers && fastrand::f64() < 0.1 {
                word = random_number();
            }
            previous = Some(word.clone());
            generated.push(word);
        }
        generated
    }

    #[cfg(test)]
    fn names(&self) -> Vec<&'static str> {
        self.lists.iter().map(|list| list.name).collect()
    }

    #[cfg(test)]
    fn sizes(&self) -> Vec<usize> {
        self.lists.iter().map(|list| list.words.len()).collect()
    }

    #[cfg(test)]
    fn selected_words(&self) -> &[&'static str] {
        &self.lists[self.selected].words
    }
}

/// Monkeytype's `getNumbers(4)`: 1–4 digits, the first never zero.
fn random_number() -> String {
    let len = fastrand::usize(1..=4);
    let mut number = String::with_capacity(len);
    number.push(char::from_digit(fastrand::u32(1..=9), 10).expect("digit"));
    for _ in 1..len {
        number.push(char::from_digit(fastrand::u32(0..=9), 10).expect("digit"));
    }
    number
}

fn capitalize_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// Contractions monkeytype swaps in, e.g. `do` -> `don't` (from its
/// `english-punctuation` pairs).
fn contraction(word: &str) -> Option<&'static str> {
    Some(match word.to_lowercase().as_str() {
        "are" => "aren't",
        "can" => "can't",
        "could" => "couldn't",
        "did" => "didn't",
        "does" => "doesn't",
        "do" => "don't",
        "had" => "hadn't",
        "has" => "hasn't",
        "have" => "haven't",
        "is" => "isn't",
        "it" => "it's",
        "i" => "i'm",
        "you" => "you're",
        "that" => "that's",
        "must" => "mustn't",
        "there" => "there's",
        "he" => "he's",
        "she" => "she's",
        "we" => "we're",
        "they" => "they're",
        "should" => "shouldn't",
        "was" => "wasn't",
        "were" => "weren't",
        "will" => "won't",
        "would" => "wouldn't",
        "going" => "goin'",
        _ => return None,
    })
}

/// Monkeytype's `punctuateWord` for English: capitalize at sentence starts,
/// end sentences 10% of the time (always on the last word), and otherwise
/// roll through quotes, brackets, `:`, `-`, `;`, `,` and contractions.
fn punctuate_word(previous: Option<&str>, word: &str, index: usize, max_index: usize) -> String {
    let last_char = previous.and_then(|prev| prev.chars().last());
    let not_comma_or_period = !matches!(last_char, Some('.' | ','));

    if index == 0 || matches!(last_char, Some('.' | '?' | '!')) {
        capitalize_first(word)
    } else if (fastrand::f64() < 0.1
        && last_char != Some('.')
        && last_char != Some(',')
        && index != max_index.saturating_sub(2))
        || index + 1 == max_index
    {
        let roll = fastrand::f64();
        let terminator = if roll <= 0.8 {
            '.'
        } else if roll < 0.9 {
            '?'
        } else {
            '!'
        };
        format!("{word}{terminator}")
    } else if fastrand::f64() < 0.01 && not_comma_or_period {
        format!("\"{word}\"")
    } else if fastrand::f64() < 0.011 && not_comma_or_period {
        format!("'{word}'")
    } else if fastrand::f64() < 0.012 && not_comma_or_period {
        format!("({word})")
    } else if fastrand::f64() < 0.013 && !matches!(last_char, Some('.' | ',' | ';')) {
        format!("{word}:")
    } else if fastrand::f64() < 0.014 && not_comma_or_period && previous != Some("-") {
        "-".to_string()
    } else if fastrand::f64() < 0.015 && !matches!(last_char, Some('.' | ',' | ';')) {
        format!("{word};")
    } else if fastrand::f64() < 0.2 && last_char != Some(',') {
        format!("{word},")
    } else if fastrand::f64() < 0.5 {
        match contraction(word) {
            Some(replacement) if word.starts_with(|c: char| c.is_ascii_uppercase()) => {
                capitalize_first(replacement)
            }
            Some(replacement) => replacement.to_string(),
            None => word.to_string(),
        }
    } else {
        word.to_string()
    }
}

/// Extract the strings of the JSON `"words"` array. The lists are plain
/// ASCII words with no escapes, but escaped quotes are skipped correctly.
fn parse_words(json: &'static str) -> Vec<&'static str> {
    let Some(array_start) = json
        .find("\"words\"")
        .and_then(|i| json[i..].find('[').map(|j| i + j + 1))
    else {
        return Vec::new();
    };
    let Some(relative_end) = json[array_start..].find(']') else {
        return Vec::new();
    };
    let end = array_start + relative_end;

    let bytes = json.as_bytes();
    let mut words = Vec::new();
    let mut i = array_start;
    while i < end {
        if bytes[i] == b'"' {
            let start = i + 1;
            let mut j = start;
            while j < end && bytes[j] != b'"' {
                if bytes[j] == b'\\' {
                    j += 1; // skip the escaped character
                }
                j += 1;
            }
            let word = &json[start..j];
            if !word.is_empty() && !word.chars().any(char::is_whitespace) {
                words.push(word);
            }
            i = j + 1;
        } else {
            i += 1;
        }
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_are_sorted_smallest_first() {
        let lists = WordLists::new();
        assert_eq!(
            lists.names(),
            vec![
                "english",
                "english_1k",
                "english_5k",
                "english_10k",
                "english_25k"
            ]
        );
        let sizes = lists.sizes();
        assert!(sizes.windows(2).all(|pair| pair[0] < pair[1]), "{sizes:?}");
        assert_eq!(sizes[0], 200);
        assert_eq!(sizes[1], 1000);
    }

    #[test]
    fn default_is_the_smallest_list() {
        let lists = WordLists::new();
        assert_eq!(lists.name(), "english");
    }

    #[test]
    fn every_word_is_usable() {
        let lists = WordLists::new();
        for list in &lists.lists {
            assert!(!list.words.is_empty(), "{} is empty", list.name);
            for word in &list.words {
                assert!(!word.is_empty());
                assert!(!word.chars().any(char::is_whitespace), "{word:?}");
            }
        }
    }

    #[test]
    fn generates_from_the_selected_list_only() {
        let mut lists = WordLists::new();
        lists.cycle(true); // english_1k
        let allowed: std::collections::HashSet<&str> =
            lists.selected_words().iter().copied().collect();
        assert_eq!(lists.words(50, false, false).len(), 50);
        for _ in 0..200 {
            assert!(allowed.contains(lists.word()));
        }
    }

    #[test]
    fn punctuation_capitalizes_after_sentence_ends() {
        assert_eq!(punctuate_word(None, "hello", 0, 10), "Hello");
        assert_eq!(punctuate_word(Some("hi."), "there", 5, 10), "There");
        assert_eq!(punctuate_word(Some("hi?"), "there", 5, 10), "There");
        assert_eq!(punctuate_word(Some("hi!"), "there", 5, 10), "There");
    }

    #[test]
    fn punctuation_ends_the_last_word() {
        for _ in 0..50 {
            let word = punctuate_word(Some("hi"), "there", 9, 10);
            assert!(
                word.ends_with(['.', '?', '!']),
                "last word should end a sentence: {word:?}"
            );
            assert!(word.starts_with("there"), "{word:?}");
        }
    }

    #[test]
    fn punctuation_produces_contractions() {
        let mut saw_contraction = false;
        for _ in 0..200 {
            let word = punctuate_word(Some("please"), "do", 5, 50);
            assert!(
                ["do", "don't", "-", "\"do\"", "'do'", "(do)"].contains(&word.as_str())
                    || word.ends_with([',', '.', '?', '!', ':', ';']),
                "unexpected punctuation result: {word:?}"
            );
            saw_contraction |= word == "don't";
        }
        assert!(saw_contraction, "no contraction was generated");
    }

    #[test]
    fn numbers_replace_some_words_with_digits() {
        let lists = WordLists::new();
        let generated = lists.words(2_000, false, true);
        let numeric: Vec<&String> = generated
            .iter()
            .filter(|word| word.chars().all(|c| c.is_ascii_digit()))
            .collect();
        assert!(
            numeric.len() > 100,
            "expected ~10% numbers, got {}",
            numeric.len()
        );
        for number in &numeric {
            assert!((1..=4).contains(&number.len()), "{number:?}");
            assert!(!number.starts_with('0'), "{number:?}");
        }
        // Without the numbers toggle there are no digits at all.
        assert!(
            lists
                .words(200, false, false)
                .iter()
                .all(|word| !word.chars().any(|c| c.is_ascii_digit()))
        );
    }

    #[test]
    fn punctuation_off_lowercases_everything() {
        let mut lists = WordLists::new();
        lists.cycle(false); // english_25k has plenty of capitals
        for word in lists.words(500, false, false) {
            assert_eq!(word, word.to_lowercase(), "{word:?}");
        }
    }

    #[test]
    fn cycling_wraps_around() {
        let mut lists = WordLists::new();
        assert!(lists.cycle(false)); // wraps to the largest
        assert_eq!(lists.name(), "english_25k");
        assert!(lists.cycle(true)); // and back to the smallest
        assert_eq!(lists.name(), "english");
    }
}
