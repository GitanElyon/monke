//! The typing test state machine: what has been typed, where the caret is,
//! and the statistics once the test is over.

use std::time::{Duration, Instant};

/// A typing test configuration.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Type for a fixed amount of time.
    Time(Duration),
    /// Type a fixed number of words.
    Words(usize),
    /// Free typing: no target text or limit, ends only on request.
    Zen,
    /// Type a quote of the chosen length.
    Quotes(QuoteLength),
    /// Type an endless stream of words; ends only on request.
    Infinite,
}

impl Mode {
    /// The mode's display name, e.g. for the pre-start status indicator.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Time(_) => "time",
            Mode::Words(_) => "words",
            Mode::Zen => "zen",
            Mode::Quotes(_) => "quotes",
            Mode::Infinite => "infinite",
        }
    }
}

/// How long a quote to type, matching monkeytype's quote length groups
/// (character counts from its quotes file).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteLength {
    Short,
    Medium,
    Long,
    Thicc,
    All,
}

impl QuoteLength {
    pub const ALL: [QuoteLength; 5] = [
        QuoteLength::Short,
        QuoteLength::Medium,
        QuoteLength::Long,
        QuoteLength::Thicc,
        QuoteLength::All,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            QuoteLength::Short => "short",
            QuoteLength::Medium => "medium",
            QuoteLength::Long => "long",
            QuoteLength::Thicc => "thicc",
            QuoteLength::All => "all",
        }
    }

    pub fn from_name(name: &str) -> Option<QuoteLength> {
        QuoteLength::ALL
            .into_iter()
            .find(|length| length.as_str() == name.to_ascii_lowercase())
    }

    /// Inclusive character-count range of quotes in this group.
    pub fn range(self) -> (usize, usize) {
        match self {
            QuoteLength::Short => (0, 100),
            QuoteLength::Medium => (101, 300),
            QuoteLength::Long => (301, 600),
            QuoteLength::Thicc => (601, usize::MAX),
            QuoteLength::All => (0, usize::MAX),
        }
    }

    /// The next (`true`) or previous length, wrapping around.
    pub fn step(self, next: bool) -> QuoteLength {
        let index = QuoteLength::ALL
            .iter()
            .position(|&l| l == self)
            .unwrap_or(1);
        let len = QuoteLength::ALL.len();
        let selected = if next {
            (index + 1) % len
        } else {
            (index + len - 1) % len
        };
        QuoteLength::ALL[selected]
    }
}

/// A snapshot of the test's performance numbers.
#[derive(Clone, Copy, Debug)]
pub struct Stats {
    /// Net words per minute: only correctly typed characters count.
    pub wpm: f64,
    /// Raw words per minute: every typed character counts.
    pub raw_wpm: f64,
    /// Correct keystrokes over all keystrokes, as a percentage.
    pub accuracy: f64,
    pub correct_chars: usize,
    pub incorrect_chars: usize,
    pub elapsed: Duration,
}

/// How many extra letters monkeytype lets you type past a word's end.
const EXTRA_LETTER_CAP: usize = 20;

pub struct Typing {
    words: Vec<String>,
    /// What the typist entered for each word.
    typed: Vec<Vec<char>>,
    current: usize,
    started_at: Option<Instant>,
    finished_at: Option<Instant>,
    keystrokes: u64,
    correct_keystrokes: u64,
    /// When each counted keystroke happened and whether it was correct,
    /// used to build the per-second results graph.
    keystroke_log: Vec<(Duration, bool)>,
    /// Zen mode: the target text is whatever has been typed, so it grows
    /// alongside `typed` and every keystroke is correct.
    zen: bool,
    /// Infinite mode: more words can be appended as the typist advances,
    /// and reaching the current end of the buffer never finishes the test.
    infinite: bool,
}

impl Typing {
    pub fn new(words: Vec<String>) -> Self {
        assert!(!words.is_empty(), "a typing test needs at least one word");
        let count = words.len();
        Self {
            words,
            typed: vec![Vec::new(); count],
            current: 0,
            started_at: None,
            finished_at: None,
            keystrokes: 0,
            correct_keystrokes: 0,
            keystroke_log: Vec::new(),
            zen: false,
            infinite: false,
        }
    }

    /// An infinite test starting from the given words. More can be appended
    /// with [`Typing::push_words`] as the typist advances.
    pub fn infinite(words: Vec<String>) -> Self {
        let mut typing = Self::new(words);
        typing.infinite = true;
        typing
    }

    /// A zen test: one empty word that grows with the typing.
    pub fn zen() -> Self {
        Self {
            words: vec![String::new()],
            typed: vec![Vec::new()],
            current: 0,
            started_at: None,
            finished_at: None,
            keystrokes: 0,
            correct_keystrokes: 0,
            keystroke_log: Vec::new(),
            zen: true,
            infinite: false,
        }
    }

    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// Whether this is an infinite test whose word stream can grow.
    pub fn is_infinite(&self) -> bool {
        self.infinite
    }

    /// Append more target words to an infinite test.
    pub fn push_words(&mut self, words: impl IntoIterator<Item = String>) {
        debug_assert!(self.infinite, "only infinite tests grow their words");
        for word in words {
            self.words.push(word);
            self.typed.push(Vec::new());
        }
    }

    /// What the typist has entered for the word at `index`.
    pub fn typed(&self, index: usize) -> &[char] {
        &self.typed[index]
    }

    pub fn current(&self) -> usize {
        self.current
    }

    pub fn started(&self) -> bool {
        self.started_at.is_some()
    }

    pub fn finished(&self) -> bool {
        self.finished_at.is_some()
    }

    pub fn elapsed(&self) -> Duration {
        match (self.started_at, self.finished_at) {
            (Some(start), Some(end)) => end.saturating_duration_since(start),
            (Some(start), None) => start.elapsed(),
            _ => Duration::ZERO,
        }
    }

    pub fn remaining(&self, limit: Duration) -> Duration {
        limit.saturating_sub(self.elapsed())
    }

    /// Push the start of the test forward, e.g. to pause the clock.
    pub fn shift_start(&mut self, by: Duration) {
        if let (Some(start), None) = (self.started_at, self.finished_at) {
            self.started_at = Some(start + by);
        }
    }

    fn start(&mut self) {
        self.started_at.get_or_insert_with(Instant::now);
    }

    fn finish(&mut self) {
        self.finished_at.get_or_insert_with(Instant::now);
    }

    fn log_keystroke(&mut self, correct: bool) {
        let at = self.elapsed();
        self.keystroke_log.push((at, correct));
    }

    /// End the test now (zen and infinite finish only on request).
    pub fn finish_now(&mut self) {
        if self.started() {
            self.finish();
        }
    }

    /// End a time-mode test once its limit has passed.
    pub fn tick(&mut self, mode: Mode) {
        if let Mode::Time(limit) = mode
            && self.started()
            && !self.finished()
            && self.elapsed() >= limit
        {
            self.finish();
        }
    }

    pub fn type_char(&mut self, c: char) {
        if self.finished() {
            return;
        }

        if self.zen {
            // The typed character becomes the target text.
            self.start();
            self.typed[self.current].push(c);
            self.words[self.current].push(c);
            self.keystrokes += 1;
            self.correct_keystrokes += 1;
            self.log_keystroke(true);
            return;
        }

        // Like monkeytype, a word can only grow 20 letters past its target.
        let target = self.words[self.current].chars().count();
        if self.typed[self.current].len() >= target + EXTRA_LETTER_CAP {
            return;
        }

        let position = self.typed[self.current].len();
        let expected = self.words[self.current].chars().nth(position);

        self.start();
        self.typed[self.current].push(c);
        self.keystrokes += 1;
        let correct = expected == Some(c);
        if correct {
            self.correct_keystrokes += 1;
        }
        self.log_keystroke(correct);

        // In words mode the last word ends the test. Infinite mode has no
        // last word: the buffer is replenished ahead of the typist.
        if !self.infinite
            && self.current + 1 == self.words.len()
            && self.typed[self.current].len() >= self.words[self.current].chars().count()
        {
            self.finish();
        }
    }

    /// Move on to the next word. Ignored if nothing has been typed yet.
    pub fn space(&mut self) {
        if self.finished() || self.typed[self.current].is_empty() {
            return;
        }

        self.start();
        self.keystrokes += 1;
        let correct = self.word_correct(self.current);
        if correct {
            self.correct_keystrokes += 1;
        }
        self.log_keystroke(correct);

        if self.zen {
            // Start a fresh word for whatever comes next.
            self.current += 1;
            self.words.push(String::new());
            self.typed.push(Vec::new());
        } else if self.current + 1 < self.words.len() {
            self.current += 1;
        }
    }

    pub fn backspace(&mut self) {
        if self.finished() {
            return;
        }

        if self.typed[self.current].pop().is_some() {
            if self.zen {
                self.words[self.current].pop();
            }
            return;
        }

        // Backspace at the start of a word steps into the previous word.
        // The next backspace deletes from there.
        if self.current > 0 {
            self.current -= 1;
        }
    }

    /// Whether every typed letter of the word matches its target exactly.
    pub fn word_correct(&self, index: usize) -> bool {
        let word = &self.words[index];
        let typed = &self.typed[index];
        typed.len() == word.chars().count() && typed.iter().zip(word.chars()).all(|(a, b)| *a == b)
    }

    /// Net words per minute for each second of the test, used by the
    /// results graph. Seconds without a correct keystroke count as zero.
    pub fn wpm_history(&self) -> Vec<f64> {
        if self.keystroke_log.is_empty() {
            return Vec::new();
        }
        let seconds = (self.elapsed().as_secs() as usize).max(1);
        let mut buckets = vec![0usize; seconds];
        for &(at, correct) in &self.keystroke_log {
            if !correct {
                continue;
            }
            let index = (at.as_secs() as usize).min(seconds - 1);
            buckets[index] += 1;
        }
        // A correct character is one fifth of a word, so per second it is
        // worth 60 / 5 = 12 words per minute.
        buckets
            .into_iter()
            .map(|count| count as f64 * 12.0)
            .collect()
    }

    pub fn stats(&self) -> Stats {
        let mut correct = 0usize;
        let mut incorrect = 0usize;

        for (index, word) in self.words.iter().enumerate() {
            let typed = &self.typed[index];
            for (position, c) in typed.iter().enumerate() {
                if word.chars().nth(position) == Some(*c) {
                    correct += 1;
                } else {
                    incorrect += 1;
                }
            }
            // The space after a correctly typed word counts as a correct
            // character once the typist has moved past it.
            if index + 1 < self.words.len()
                && typed.len() == word.chars().count()
                && self.word_correct(index)
                && !self.typed[index + 1].is_empty()
            {
                correct += 1;
            }
        }

        let elapsed = self.elapsed();
        let minutes = elapsed.as_secs_f64() / 60.0;
        let (wpm, raw_wpm) = if minutes > 0.0 {
            (
                (correct as f64 / 5.0) / minutes,
                ((correct + incorrect) as f64 / 5.0) / minutes,
            )
        } else {
            (0.0, 0.0)
        };
        let accuracy = if self.keystrokes == 0 {
            100.0
        } else {
            self.correct_keystrokes as f64 / self.keystrokes as f64 * 100.0
        };

        Stats {
            wpm,
            raw_wpm,
            accuracy,
            correct_chars: correct,
            incorrect_chars: incorrect,
            elapsed,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_typing() -> Typing {
        Typing::new(vec!["hello".into(), "world".into(), "again".into()])
    }

    #[test]
    fn types_and_advances() {
        let mut typing = test_typing();
        for c in "hello".chars() {
            typing.type_char(c);
        }
        assert!(typing.started());
        typing.space();
        assert_eq!(typing.current(), 1);
        assert_eq!(typing.typed(0), &['h', 'e', 'l', 'l', 'o']);
    }

    #[test]
    fn shift_start_moves_the_clock_back() {
        let mut typing = Typing::new(vec!["ab".into()]);
        typing.type_char('a');
        typing.shift_start(Duration::from_secs(1));
        // The start is now in the future, so no time has elapsed.
        assert_eq!(typing.elapsed(), Duration::ZERO);
    }

    #[test]
    fn extras_are_capped_twenty_past_the_word() {
        let mut typing = Typing::new(vec!["ab".into(), "cd".into()]);
        for c in "ab".chars() {
            typing.type_char(c);
        }
        for _ in 0..30 {
            typing.type_char('z');
        }
        assert_eq!(typing.typed(0).len(), 2 + EXTRA_LETTER_CAP);
    }

    #[test]
    fn overtyping_is_allowed_and_counts_as_wrong() {
        let mut typing = test_typing();
        for c in "hello!!".chars() {
            typing.type_char(c);
        }
        assert_eq!(typing.typed(0), &['h', 'e', 'l', 'l', 'o', '!', '!']);
        let stats = typing.stats();
        assert_eq!(stats.correct_chars, 5);
        assert_eq!(stats.incorrect_chars, 2);
    }

    #[test]
    fn backspace_deletes_then_walks_back() {
        let mut typing = test_typing();
        typing.type_char('h');
        typing.type_char('i');
        typing.space();
        assert_eq!(typing.current(), 1);

        typing.backspace(); // step back into word 0, nothing deleted yet
        assert_eq!(typing.current(), 0);
        assert_eq!(typing.typed(0), &['h', 'i']);

        typing.backspace();
        assert_eq!(typing.typed(0), &['h']);
    }

    #[test]
    fn last_word_finishes_words_mode() {
        let mut typing = Typing::new(vec!["ab".into()]);
        typing.type_char('a');
        assert!(!typing.finished());
        typing.type_char('b');
        assert!(typing.finished());
    }

    #[test]
    fn time_limit_finishes_test() {
        let mut typing = Typing::new(vec!["hello".into()]);
        let mode = Mode::Time(Duration::from_millis(0));
        typing.type_char('h');
        typing.tick(mode);
        assert!(typing.finished());
    }

    #[test]
    fn accuracy_counts_mistakes_even_when_fixed() {
        let mut typing = Typing::new(vec!["ab".into()]);
        typing.type_char('x');
        typing.backspace();
        typing.type_char('a');
        typing.type_char('b');
        assert!(typing.stats().accuracy < 100.0);
    }

    #[test]
    fn perfect_typing_is_accurate() {
        let mut typing = Typing::new(vec!["ab".into()]);
        typing.type_char('a');
        typing.type_char('b');
        assert_eq!(typing.stats().accuracy, 100.0);
    }

    fn type_text(typing: &mut Typing, text: &str) {
        for c in text.chars() {
            if c == ' ' {
                typing.space();
            } else {
                typing.type_char(c);
            }
        }
    }

    #[test]
    fn zen_typed_text_becomes_the_words() {
        let mut typing = Typing::zen();
        type_text(&mut typing, "hi there");
        assert_eq!(typing.words(), ["hi".to_string(), "there".to_string()]);
        assert_eq!(typing.typed(0), &['h', 'i']);
        assert_eq!(typing.current(), 1);
    }

    #[test]
    fn zen_backspace_deletes_from_word_and_target() {
        let mut typing = Typing::zen();
        type_text(&mut typing, "ab cd");

        typing.backspace();
        assert_eq!(typing.words()[1], "c");
        typing.backspace(); // empties word 1
        typing.backspace(); // steps back into word 0
        assert_eq!(typing.current(), 0);
        typing.backspace();
        assert_eq!(typing.words()[0], "a");
        assert_eq!(typing.typed(0), &['a']);
    }

    #[test]
    fn zen_has_no_mistakes() {
        let mut typing = Typing::zen();
        type_text(&mut typing, "xyz abc");
        let stats = typing.stats();
        assert_eq!(stats.accuracy, 100.0);
        assert_eq!(stats.incorrect_chars, 0);
        // 3 + 3 letters, plus the space after the first word.
        assert_eq!(stats.correct_chars, 7);
    }

    #[test]
    fn zen_ends_only_on_request() {
        let mut typing = Typing::zen();
        typing.type_char('a');
        typing.tick(Mode::Zen);
        assert!(!typing.finished());
        typing.finish_now();
        assert!(typing.finished());
    }

    #[test]
    fn wpm_history_is_empty_before_typing() {
        let typing = Typing::new(vec!["hello".into()]);
        assert!(typing.wpm_history().is_empty());
    }

    #[test]
    fn wpm_history_counts_correct_keystrokes_per_second() {
        let mut typing = Typing::new(vec!["hello".into(), "world".into()]);
        type_text(&mut typing, "hello world");
        // 11 correct keystrokes in the first second: 11 / 5 * 60 = 132 wpm.
        assert_eq!(typing.wpm_history(), vec![132.0]);
    }

    #[test]
    fn wpm_history_excludes_incorrect_keystrokes() {
        let mut typing = Typing::new(vec!["hello".into(), "world".into()]);
        type_text(&mut typing, "hexlo world");
        // "h e _ l o" + wrong space (4 correct), then "world" (5) = 9.
        assert_eq!(typing.wpm_history(), vec![108.0]);
    }

    #[test]
    fn infinite_does_not_finish_at_the_buffer_end() {
        let mut typing = Typing::infinite(vec!["ab".into()]);
        assert!(typing.is_infinite());
        for c in "ab".chars() {
            typing.type_char(c);
        }
        // Reaching the end of the available words does not end the test.
        assert!(!typing.finished());

        typing.push_words(["cd".to_string()]);
        typing.space();
        assert_eq!(typing.current(), 1);
        for c in "cd".chars() {
            typing.type_char(c);
        }
        assert!(!typing.finished());

        typing.finish_now();
        assert!(typing.finished());
        assert_eq!(typing.stats().correct_chars, 5); // "ab" + space + "cd"
        assert_eq!(typing.stats().incorrect_chars, 0);
    }
}
