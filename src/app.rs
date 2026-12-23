//! Application state and key handling.

use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::typing::{Mode, QuoteLength, Typing};
use crate::words::{QuoteBook, WordLists};

pub const DEFAULT_WORDS: usize = 100;
pub const DEFAULT_TIME: u64 = 30;

/// Presets cycled by the up/down arrows.
const TIME_PRESETS: [u64; 5] = [15, 30, 60, 120, 300];
const WORD_PRESETS: [usize; 6] = [10, 25, 50, 100, 200, 500];

/// Enough words to outlast any time-mode test.
const TIME_MODE_BUFFER: usize = 1_000;

/// Words generated up front for infinite mode, and how many unseen words
/// are kept buffered ahead of the typist before more are generated.
const INFINITE_BUFFER: usize = 512;
const INFINITE_AHEAD: usize = 256;
const INFINITE_CHUNK: usize = 128;

/// Largest values accepted through the menu's numeric editor.
const MAX_TIME_SECS: u64 = 86_400;
const MAX_WORDS: usize = 10_000;

/// A selectable row of the escape menu. The version row is informational
/// and not part of this list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuRow {
    Mode,
    Value,
    Wordlist,
    Punctuation,
    Numbers,
}

impl MenuRow {
    const ALL: [MenuRow; 5] = [
        MenuRow::Mode,
        MenuRow::Value,
        MenuRow::Wordlist,
        MenuRow::Punctuation,
        MenuRow::Numbers,
    ];

    fn step(self, down: bool) -> MenuRow {
        let index = MenuRow::ALL
            .iter()
            .position(|&row| row == self)
            .unwrap_or(0);
        let len = MenuRow::ALL.len();
        let next = if down {
            (index + 1) % len
        } else {
            (index + len - 1) % len
        };
        MenuRow::ALL[next]
    }
}

pub struct App {
    mode: Mode,
    /// Remembered words-mode value, kept while another mode is active.
    words_count: usize,
    /// Remembered time-mode value, in seconds.
    time_secs: u64,
    typing: Typing,
    /// All word lists; `word_lists` selects the active one.
    word_lists: WordLists,
    /// The quote collection quotes mode picks from.
    quote_book: QuoteBook,
    /// Remembered quote length, kept while another mode is active.
    quote_length: QuoteLength,
    punctuation: bool,
    numbers: bool,
    menu_open: bool,
    /// The highlighted menu row.
    menu_row: MenuRow,
    /// In-progress numeric edit of the value row, if any.
    editing: Option<String>,
    /// When the menu was opened mid-test, so the clock can be paused.
    menu_paused_at: Option<Instant>,
    /// Whether the results screen is showing the WPM graph.
    graph_open: bool,
    pub quit: bool,
}

impl App {
    pub fn new(mode: Mode) -> Self {
        let (words_count, time_secs, quote_length) = match mode {
            Mode::Words(count) => (count, DEFAULT_TIME, QuoteLength::Medium),
            Mode::Time(limit) => (DEFAULT_WORDS, limit.as_secs(), QuoteLength::Medium),
            Mode::Zen => (DEFAULT_WORDS, DEFAULT_TIME, QuoteLength::Medium),
            Mode::Quotes(length) => (DEFAULT_WORDS, DEFAULT_TIME, length),
            Mode::Infinite => (DEFAULT_WORDS, DEFAULT_TIME, QuoteLength::Medium),
        };
        let word_lists = WordLists::new();
        let quote_book = QuoteBook::new();
        let typing = Self::fresh_typing(mode, &word_lists, &quote_book, false, false);
        Self {
            mode,
            words_count,
            time_secs,
            typing,
            word_lists,
            quote_book,
            quote_length,
            punctuation: false,
            numbers: false,
            menu_open: false,
            menu_row: MenuRow::Mode,
            editing: None,
            menu_paused_at: None,
            graph_open: false,
            quit: false,
        }
    }

    fn buffer_size(mode: Mode) -> usize {
        match mode {
            Mode::Time(_) => TIME_MODE_BUFFER,
            Mode::Words(count) => count,
            Mode::Zen | Mode::Quotes(_) => 0,
            Mode::Infinite => INFINITE_BUFFER,
        }
    }

    /// Build a fresh test for `mode`. Quotes pick a new random quote and
    /// are typed verbatim, so the punctuation/numbers transforms don't
    /// apply to them.
    fn fresh_typing(
        mode: Mode,
        word_lists: &WordLists,
        quote_book: &QuoteBook,
        punctuation: bool,
        numbers: bool,
    ) -> Typing {
        match mode {
            Mode::Zen => Typing::zen(),
            Mode::Quotes(length) => Typing::new(
                quote_book
                    .pick(length)
                    .split_whitespace()
                    .map(str::to_string)
                    .collect(),
            ),
            Mode::Infinite => Typing::infinite(word_lists.words_continuing(
                INFINITE_BUFFER,
                punctuation,
                numbers,
                None,
                0,
                usize::MAX,
            )),
            _ => Typing::new(word_lists.words(Self::buffer_size(mode), punctuation, numbers)),
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    pub fn typing(&self) -> &Typing {
        &self.typing
    }

    pub fn menu_open(&self) -> bool {
        self.menu_open
    }

    /// Whether the results screen is showing the WPM graph.
    pub fn graph_open(&self) -> bool {
        self.graph_open
    }

    /// Name of the active word list, e.g. `"english_1k"`.
    pub fn word_list_name(&self) -> &'static str {
        self.word_lists.name()
    }

    /// Switch to the next/previous word list and restart with its words.
    pub fn cycle_word_list(&mut self, next: bool) {
        if self.word_lists.cycle(next) {
            self.restart();
        }
    }

    pub fn punctuation(&self) -> bool {
        self.punctuation
    }

    pub fn numbers(&self) -> bool {
        self.numbers
    }

    /// Whether the punctuation/numbers transforms apply in the active mode.
    /// Zen has no target text and quotes are typed verbatim, so they don't.
    pub fn supports_word_transforms(&self) -> bool {
        matches!(self.mode, Mode::Time(_) | Mode::Words(_) | Mode::Infinite)
    }

    /// The currently highlighted menu row.
    pub fn menu_row(&self) -> MenuRow {
        self.menu_row
    }

    /// The in-progress numeric edit, if the value row is being edited.
    pub fn menu_editing(&self) -> Option<&str> {
        self.editing.as_deref()
    }

    fn toggle_punctuation(&mut self) {
        if !self.supports_word_transforms() {
            return;
        }
        self.punctuation = !self.punctuation;
        self.restart();
    }

    fn toggle_numbers(&mut self) {
        if !self.supports_word_transforms() {
            return;
        }
        self.numbers = !self.numbers;
        self.restart();
    }

    fn move_selection(&mut self, down: bool) {
        self.menu_row = self.menu_row.step(down);
    }

    /// Left/right on the highlighted row: step its value.
    fn adjust_selected(&mut self, right: bool) {
        match self.menu_row {
            MenuRow::Mode => self.cycle_mode(right),
            MenuRow::Value => self.adjust(right),
            MenuRow::Wordlist => self.cycle_word_list(right),
            MenuRow::Punctuation => self.toggle_punctuation(),
            MenuRow::Numbers => self.toggle_numbers(),
        }
    }

    /// Enter on the highlighted row: edit it, or activate it.
    fn activate_selected(&mut self) {
        match self.menu_row {
            MenuRow::Mode => self.cycle_mode(true),
            // Time/words take a typed value; the other modes do not.
            MenuRow::Value if matches!(self.mode, Mode::Time(_) | Mode::Words(_)) => {
                self.editing = Some(String::new())
            }
            MenuRow::Value => {}
            MenuRow::Wordlist => self.cycle_word_list(true),
            MenuRow::Punctuation => self.toggle_punctuation(),
            MenuRow::Numbers => self.toggle_numbers(),
        }
    }

    /// Apply the edited value (empty or zero leaves the setting unchanged).
    fn commit_edit(&mut self) {
        let Some(buffer) = self.editing.take() else {
            return;
        };
        let Ok(value) = buffer.parse::<u64>() else {
            return;
        };
        if value == 0 {
            return;
        }
        match self.mode {
            Mode::Time(_) => {
                self.time_secs = value.min(MAX_TIME_SECS);
                self.mode = Mode::Time(Duration::from_secs(self.time_secs));
            }
            Mode::Words(_) => {
                self.words_count = (value.min(MAX_WORDS as u64)) as usize;
                self.mode = Mode::Words(self.words_count);
            }
            // The other modes have no numeric value to set.
            Mode::Zen | Mode::Quotes(_) | Mode::Infinite => return,
        }
        self.restart();
    }

    /// Open or close the escape menu, pausing a running test while it's open.
    fn toggle_menu(&mut self) {
        self.menu_open = !self.menu_open;
        if self.menu_open {
            if self.typing.started() && !self.typing.finished() {
                self.menu_paused_at = Some(Instant::now());
            }
        } else if let Some(paused_at) = self.menu_paused_at.take() {
            self.typing.shift_start(paused_at.elapsed());
        }
    }

    /// Generate more words for infinite mode whenever the typist gets
    /// within `INFINITE_AHEAD` words of the end of the buffer.
    fn ensure_infinite_buffer(&mut self) {
        if !self.typing.is_infinite() || self.typing.finished() {
            return;
        }
        while self.typing.words().len() < self.typing.current() + INFINITE_AHEAD {
            let start = self.typing.words().len();
            let previous = self.typing.words().last().cloned();
            let chunk = self.word_lists.words_continuing(
                INFINITE_CHUNK,
                self.punctuation,
                self.numbers,
                previous.as_deref(),
                start,
                usize::MAX,
            );
            self.typing.push_words(chunk);
        }
    }

    pub fn restart(&mut self) {
        self.graph_open = false;
        self.typing = Self::fresh_typing(
            self.mode,
            &self.word_lists,
            &self.quote_book,
            self.punctuation,
            self.numbers,
        );
    }

    /// Cycle through time, words, zen, quotes, and infinite, remembering
    /// each mode's value.
    pub fn cycle_mode(&mut self, next: bool) {
        let modes = [
            Mode::Time(Duration::from_secs(self.time_secs)),
            Mode::Words(self.words_count),
            Mode::Zen,
            Mode::Quotes(self.quote_length),
            Mode::Infinite,
        ];
        let index = match self.mode {
            Mode::Time(_) => 0,
            Mode::Words(_) => 1,
            Mode::Zen => 2,
            Mode::Quotes(_) => 3,
            Mode::Infinite => 4,
        };
        let len = modes.len();
        let selected = if next {
            (index + 1) % len
        } else {
            (index + len - 1) % len
        };
        self.mode = modes[selected];
        self.restart();
    }

    /// Step the active mode's value to the next preset up or down.
    pub fn adjust(&mut self, up: bool) {
        let changed = match self.mode {
            Mode::Words(count) => {
                let next = next_preset(count, &WORD_PRESETS, up);
                self.words_count = next;
                self.mode = Mode::Words(next);
                next != count
            }
            Mode::Time(limit) => {
                let next = next_preset(limit.as_secs(), &TIME_PRESETS, up);
                self.time_secs = next;
                self.mode = Mode::Time(Duration::from_secs(next));
                next != limit.as_secs()
            }
            // Zen and infinite have no value to step.
            Mode::Zen | Mode::Infinite => false,
            Mode::Quotes(length) => {
                let next = length.step(up);
                self.quote_length = next;
                self.mode = Mode::Quotes(next);
                next != length
            }
        };
        if changed {
            self.restart();
        }
    }

    /// Advance timers. Call once per event-loop iteration.
    pub fn tick(&mut self) {
        self.ensure_infinite_buffer();
        if self.menu_open {
            return;
        }
        self.typing.tick(self.mode);
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        // Quitting is strictly delegated to ctrl+c.
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            if key.code == KeyCode::Char('c') {
                self.quit = true;
            }
            return;
        }

        self.ensure_infinite_buffer();

        if self.menu_open {
            if self.editing.is_some() {
                // Editing the value row: digits, backspace, enter, esc.
                match key.code {
                    KeyCode::Esc => self.editing = None,
                    KeyCode::Enter => self.commit_edit(),
                    KeyCode::Backspace => {
                        if let Some(buffer) = &mut self.editing {
                            buffer.pop();
                        }
                    }
                    KeyCode::Char(c) if c.is_ascii_digit() => {
                        if let Some(buffer) = &mut self.editing
                            && buffer.len() < 6
                        {
                            buffer.push(c);
                        }
                    }
                    _ => {}
                }
                return;
            }

            // Navigating: up/down select a row, left/right change it,
            // enter activates or edits it. Everything else is ignored.
            match key.code {
                KeyCode::Esc => self.toggle_menu(),
                KeyCode::Up => self.move_selection(false),
                KeyCode::Down => self.move_selection(true),
                KeyCode::Left => self.adjust_selected(false),
                KeyCode::Right => self.adjust_selected(true),
                KeyCode::Enter => self.activate_selected(),
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Esc => self.toggle_menu(),
            KeyCode::Tab => self.cycle_mode(true),
            // Like monkeytype, Enter ends a zen test (Shift+Enter works too
            // where the terminal reports it); many terminals cannot tell
            // them apart, so plain Enter finishes zen and infinite as well.
            // Once the results are showing, Enter falls through to restart.
            KeyCode::Enter
                if matches!(self.mode, Mode::Zen | Mode::Infinite) && !self.typing.finished() =>
            {
                self.typing.finish_now();
            }
            KeyCode::Enter => self.restart(),
            // Only after a run is finished does G toggle the results graph.
            KeyCode::Char('g' | 'G') if self.typing.finished() => {
                self.graph_open = !self.graph_open;
            }
            KeyCode::Up => self.adjust(true),
            KeyCode::Down => self.adjust(false),
            KeyCode::Backspace => self.typing.backspace(),
            KeyCode::Char(' ') => self.typing.space(),
            KeyCode::Char(c) => self.typing.type_char(c),
            _ => {}
        }
    }
}

/// The nearest preset above (or below) the current value, clamped at the ends.
fn next_preset<T: Copy + Ord>(current: T, presets: &[T], up: bool) -> T {
    let next = if up {
        presets.iter().copied().find(|&preset| preset > current)
    } else {
        presets
            .iter()
            .rev()
            .copied()
            .find(|&preset| preset < current)
    };
    next.unwrap_or(current)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(key(code));
    }

    #[test]
    fn tab_toggles_and_remembers_values() {
        let mut app = App::new(Mode::Words(25));
        assert_eq!(app.mode(), Mode::Words(25));

        // Tab cycles time -> words -> zen -> quotes -> infinite -> time.
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Zen);

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Medium));

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Infinite);

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Up);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(60)));

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Words(25));

        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(60)));
    }

    #[test]
    fn up_down_cycle_presets() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Up);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(60)));
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(15)));
        // Clamped at the ends.
        press(&mut app, KeyCode::Down);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(15)));
    }

    #[test]
    fn enter_restarts_the_test() {
        let mut app = App::new(Mode::Words(10));
        press(&mut app, KeyCode::Char('a'));
        assert!(app.typing().started());
        press(&mut app, KeyCode::Enter);
        assert!(!app.typing().started());
    }

    #[test]
    fn esc_opens_and_closes_the_menu() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Esc);
        assert!(app.menu_open());
        assert!(!app.quit);
        press(&mut app, KeyCode::Esc);
        assert!(!app.menu_open());
        assert!(!app.quit);
    }

    #[test]
    fn ctrl_c_is_the_only_way_to_quit() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Esc);
        assert!(!app.quit);

        app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
        assert!(app.quit);
    }

    #[test]
    fn typing_is_ignored_while_the_menu_is_open() {
        let mut app = App::new(Mode::Words(10));
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Char('a'));
        assert!(!app.typing().started());
    }

    #[test]
    fn menu_left_right_cycle_word_lists() {
        let mut app = App::new(Mode::Words(10));
        assert_eq!(app.word_list_name(), "english"); // default: smallest

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down); // wordlist row
        press(&mut app, KeyCode::Right);
        assert_eq!(app.word_list_name(), "english_1k");
        press(&mut app, KeyCode::Right);
        assert_eq!(app.word_list_name(), "english_5k");
        press(&mut app, KeyCode::Left);
        assert_eq!(app.word_list_name(), "english_1k");
        press(&mut app, KeyCode::Left);
        press(&mut app, KeyCode::Left); // wraps to the largest
        assert_eq!(app.word_list_name(), "english_25k");
    }

    #[test]
    fn changing_the_list_restarts_the_test() {
        let mut app = App::new(Mode::Words(10));
        press(&mut app, KeyCode::Char('a'));
        assert!(app.typing().started());

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down); // wordlist row
        press(&mut app, KeyCode::Right);
        assert!(!app.typing().started());
    }

    #[test]
    fn menu_navigation_wraps_around() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.menu_row(), MenuRow::Mode);

        press(&mut app, KeyCode::Down);
        assert_eq!(app.menu_row(), MenuRow::Value);
        press(&mut app, KeyCode::Down);
        assert_eq!(app.menu_row(), MenuRow::Wordlist);
        press(&mut app, KeyCode::Up);
        assert_eq!(app.menu_row(), MenuRow::Value);
        press(&mut app, KeyCode::Up);
        press(&mut app, KeyCode::Up); // wraps to the last row
        assert_eq!(app.menu_row(), MenuRow::Numbers);
    }

    #[test]
    fn left_right_only_change_the_selected_row() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Esc);
        // Mode row: Right toggles to words mode, nothing else changes.
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Words(DEFAULT_WORDS));
        assert_eq!(app.word_list_name(), "english");

        // Value row: Right steps the word count preset.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Words(200));

        // Wordlist row: Right cycles the list, mode is untouched.
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.word_list_name(), "english_1k");
        assert_eq!(app.mode(), Mode::Words(200));
    }

    #[test]
    fn enter_edits_the_time_value() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down); // value row
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.menu_editing(), Some(""));

        press(&mut app, KeyCode::Char('4'));
        press(&mut app, KeyCode::Char('5'));
        press(&mut app, KeyCode::Char('x')); // ignored
        assert_eq!(app.menu_editing(), Some("45"));

        press(&mut app, KeyCode::Enter);
        assert_eq!(app.menu_editing(), None);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(45)));
    }

    #[test]
    fn esc_cancels_an_edit() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('9'));
        press(&mut app, KeyCode::Esc); // cancels the edit, menu stays open

        assert_eq!(app.menu_editing(), None);
        assert!(app.menu_open());
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(30)));
    }

    #[test]
    fn edit_backspace_and_empty_confirm() {
        let mut app = App::new(Mode::Words(25));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Enter); // empty: no change
        assert_eq!(app.mode(), Mode::Words(25));

        press(&mut app, KeyCode::Enter);
        for c in "123".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.mode(), Mode::Words(12));
    }

    #[test]
    fn menu_toggles_punctuation_and_numbers() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        assert!(!app.punctuation());
        assert!(!app.numbers());

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down);
        press(&mut app, KeyCode::Down); // punctuation row
        press(&mut app, KeyCode::Right);
        assert!(app.punctuation());

        press(&mut app, KeyCode::Down); // numbers row
        press(&mut app, KeyCode::Enter);
        assert!(app.numbers());
    }

    #[test]
    fn zen_and_quotes_disable_punctuation_and_numbers() {
        for mode in [Mode::Zen, Mode::Quotes(QuoteLength::Medium)] {
            let mut app = App::new(mode);
            assert!(!app.supports_word_transforms());

            press(&mut app, KeyCode::Esc);
            press(&mut app, KeyCode::Down);
            press(&mut app, KeyCode::Down);
            press(&mut app, KeyCode::Down); // punctuation row
            press(&mut app, KeyCode::Right);
            press(&mut app, KeyCode::Enter);
            assert!(!app.punctuation());

            press(&mut app, KeyCode::Down); // numbers row
            press(&mut app, KeyCode::Right);
            press(&mut app, KeyCode::Enter);
            assert!(!app.numbers());
        }
    }

    #[test]
    fn word_modes_still_allow_punctuation_and_numbers() {
        for mode in [
            Mode::Time(Duration::from_secs(30)),
            Mode::Infinite,
            Mode::Words(10),
        ] {
            let app = App::new(mode);
            assert!(app.supports_word_transforms());
        }
    }

    #[test]
    fn left_right_outside_the_menu_do_nothing() {
        let mut app = App::new(Mode::Words(10));
        press(&mut app, KeyCode::Right);
        assert_eq!(app.word_list_name(), "english");
    }

    #[test]
    fn menu_pauses_the_clock() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Char('a'));
        std::thread::sleep(Duration::from_millis(30));

        press(&mut app, KeyCode::Esc); // open
        std::thread::sleep(Duration::from_millis(150));
        press(&mut app, KeyCode::Esc); // close

        let elapsed = app.typing().elapsed();
        assert!(
            elapsed < Duration::from_millis(120),
            "time spent in the menu was counted: {elapsed:?}"
        );
    }

    #[test]
    fn tab_cycles_through_all_modes() {
        let mut app = App::new(Mode::Zen);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Medium));
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Infinite);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(30)));
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Words(DEFAULT_WORDS));
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Zen);
    }

    #[test]
    fn menu_mode_row_cycles_both_ways() {
        let mut app = App::new(Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Words(DEFAULT_WORDS));
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Zen);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Medium));
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Infinite);
        press(&mut app, KeyCode::Left);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Medium));
    }

    #[test]
    fn zen_finishes_on_enter_and_restarts_after() {
        let mut app = App::new(Mode::Zen);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('b'));
        assert!(!app.typing().finished());

        press(&mut app, KeyCode::Enter);
        assert!(app.typing().finished());

        press(&mut app, KeyCode::Enter); // results screen: restart
        assert!(!app.typing().started());
        assert_eq!(app.mode(), Mode::Zen);
    }

    #[test]
    fn zen_value_row_has_no_value_to_change() {
        let mut app = App::new(Mode::Zen);

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down); // value row
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Zen);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.menu_editing(), None);
    }

    #[test]
    fn infinite_finishes_on_enter_and_restarts_after() {
        let mut app = App::new(Mode::Infinite);
        let first = app.typing().words()[0].clone();
        for c in first.chars() {
            press(&mut app, KeyCode::Char(c));
        }
        assert!(!app.typing().finished());

        press(&mut app, KeyCode::Enter);
        assert!(app.typing().finished());

        press(&mut app, KeyCode::Enter); // results screen: restart
        assert!(!app.typing().started());
        assert_eq!(app.mode(), Mode::Infinite);
    }

    #[test]
    fn infinite_generates_more_words_as_you_type() {
        let mut app = App::new(Mode::Infinite);
        assert!(app.typing().is_infinite());

        // Type well past the initial buffer; more words must keep coming.
        for _ in 0..600 {
            let word = app.typing().words()[app.typing().current()].clone();
            for c in word.chars() {
                press(&mut app, KeyCode::Char(c));
            }
            press(&mut app, KeyCode::Char(' '));
        }

        assert_eq!(app.typing().current(), 600);
        assert!(app.typing().words().len() > app.typing().current());
        assert!(!app.typing().finished());
    }

    #[test]
    fn infinite_value_row_has_no_value_to_change() {
        let mut app = App::new(Mode::Infinite);

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down); // value row
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Infinite);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.menu_editing(), None);
    }

    #[test]
    fn quotes_starts_with_a_quote_of_the_chosen_length() {
        let app = App::new(Mode::Quotes(QuoteLength::Medium));
        let text = app.typing().words().join(" ");
        let len = text.chars().count();
        assert!(
            (101..=300).contains(&len),
            "quote was {len} chars: {text:?}"
        );
    }

    #[test]
    fn g_toggles_the_graph_only_after_finishing() {
        let mut app = App::new(Mode::Zen);
        press(&mut app, KeyCode::Char('a'));
        press(&mut app, KeyCode::Char('g'));
        assert!(!app.graph_open());
        assert!(app.typing().words()[0].contains('g'));

        press(&mut app, KeyCode::Enter); // finish the zen run
        assert!(app.typing().finished());
        assert!(!app.graph_open()); // hidden by default

        press(&mut app, KeyCode::Char('g'));
        assert!(app.graph_open());
        press(&mut app, KeyCode::Char('G'));
        assert!(!app.graph_open());

        press(&mut app, KeyCode::Char('g'));
        press(&mut app, KeyCode::Enter); // restart hides it again
        assert!(!app.typing().finished());
        assert!(!app.graph_open());
    }

    #[test]
    fn menu_value_row_cycles_quote_length() {
        let mut app = App::new(Mode::Quotes(QuoteLength::Medium));

        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::Down); // value (length) row
        press(&mut app, KeyCode::Right);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Long));
        press(&mut app, KeyCode::Left);
        assert_eq!(app.mode(), Mode::Quotes(QuoteLength::Medium));
        // Length is stepped, not typed.
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.menu_editing(), None);
    }
}
