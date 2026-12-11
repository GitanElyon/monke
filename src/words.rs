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

    pub fn words(&self, count: usize) -> Vec<String> {
        (0..count).map(|_| self.word().to_string()).collect()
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
        assert_eq!(lists.words(50).len(), 50);
        for _ in 0..200 {
            assert!(allowed.contains(lists.word()));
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
