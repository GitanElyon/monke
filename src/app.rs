//! Application state and key handling.

use std::time::{Duration, Instant};

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::typing::{Mode, Typing};
use crate::words::WordLists;

pub const DEFAULT_WORDS: usize = 100;
pub const DEFAULT_TIME: u64 = 30;

/// Presets cycled by the up/down arrows.
const TIME_PRESETS: [u64; 5] = [15, 30, 60, 120, 300];
const WORD_PRESETS: [usize; 6] = [10, 25, 50, 100, 200, 500];

/// Enough words to outlast any time-mode test.
const TIME_MODE_BUFFER: usize = 1_000;

pub struct App {
    mode: Mode,
    /// Remembered words-mode value, kept while another mode is active.
    words_count: usize,
    /// Remembered time-mode value, in seconds.
    time_secs: u64,
    typing: Typing,
    /// All word lists; `word_lists` selects the active one.
    word_lists: WordLists,
    menu_open: bool,
    /// When the menu was opened mid-test, so the clock can be paused.
    menu_paused_at: Option<Instant>,
    pub quit: bool,
}

impl App {
    pub fn new(mode: Mode) -> Self {
        let (words_count, time_secs) = match mode {
            Mode::Words(count) => (count, DEFAULT_TIME),
            Mode::Time(limit) => (DEFAULT_WORDS, limit.as_secs()),
        };
        let word_lists = WordLists::new();
        let typing = Typing::new(word_lists.words(Self::buffer_size(mode)));
        Self {
            mode,
            words_count,
            time_secs,
            typing,
            word_lists,
            menu_open: false,
            menu_paused_at: None,
            quit: false,
        }
    }

    fn buffer_size(mode: Mode) -> usize {
        match mode {
            Mode::Time(_) => TIME_MODE_BUFFER,
            Mode::Words(count) => count,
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

    pub fn restart(&mut self) {
        self.typing = Typing::new(self.word_lists.words(Self::buffer_size(self.mode)));
    }

    /// Switch between words and time mode, remembering each mode's value.
    pub fn toggle_mode(&mut self) {
        self.mode = match self.mode {
            Mode::Words(_) => Mode::Time(Duration::from_secs(self.time_secs)),
            Mode::Time(_) => Mode::Words(self.words_count),
        };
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
        };
        if changed {
            self.restart();
        }
    }

    /// Advance timers. Call once per event-loop iteration.
    pub fn tick(&mut self) {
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

        if self.menu_open {
            match key.code {
                KeyCode::Esc => self.toggle_menu(),
                KeyCode::Tab => self.toggle_mode(),
                KeyCode::Up => self.adjust(true),
                KeyCode::Down => self.adjust(false),
                KeyCode::Right => self.cycle_word_list(true),
                KeyCode::Left => self.cycle_word_list(false),
                // Everything else, including typing, is ignored.
                _ => {}
            }
            return;
        }

        match key.code {
            KeyCode::Esc => self.toggle_menu(),
            KeyCode::Tab => self.toggle_mode(),
            KeyCode::Enter => self.restart(),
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

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(30)));

        press(&mut app, KeyCode::Up);
        assert_eq!(app.mode(), Mode::Time(Duration::from_secs(60)));

        press(&mut app, KeyCode::Tab);
        assert_eq!(app.mode(), Mode::Words(25));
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
        press(&mut app, KeyCode::Right);
        assert!(!app.typing().started());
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
}
