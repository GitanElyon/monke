//! Word supply for the typing test: monkeytype's 1,000 most common words.

use crate::common::COMMON_WORDS;

/// A random word from the common-word list.
pub fn word() -> &'static str {
    COMMON_WORDS[fastrand::usize(..COMMON_WORDS.len())]
}

pub fn words(count: usize) -> Vec<String> {
    (0..count).map(|_| word().to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_is_exactly_the_common_thousand() {
        assert_eq!(COMMON_WORDS.len(), 1000);
    }

    #[test]
    fn every_word_is_typeable() {
        for word in COMMON_WORDS {
            assert!(!word.is_empty());
            assert!(word.bytes().all(|b| b.is_ascii_alphabetic()), "{word:?}");
        }
    }

    #[test]
    fn generates_the_requested_count() {
        assert_eq!(words(25).len(), 25);
    }
}
