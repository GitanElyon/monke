//! Rendering: a mostly blank terminal, the words, and a timer.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
};

use crate::app::App;
use crate::typing::{Mode, Typing};

const ACCENT: Color = Color::Yellow;
const UNTYPED: Color = Color::DarkGray;
const CORRECT: Color = Color::White;
const WRONG: Color = Color::Red;
const DIM: Color = Color::DarkGray;

/// Left and right margin for the words and the timer.
const MARGIN_X: u16 = 4;

/// Blank lines between the timer and the first line of text.
const STATUS_GAP: u16 = 2;

fn untyped_style() -> Style {
    Style::default().fg(UNTYPED)
}

fn correct_style() -> Style {
    Style::default().fg(CORRECT)
}

fn wrong_style() -> Style {
    Style::default()
        .fg(WRONG)
        .add_modifier(Modifier::UNDERLINED)
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = inset(frame.area());
    if app.typing().finished() {
        draw_results(frame, area, app);
    } else {
        draw_test(frame, area, app);
    }
}

/// Apply the horizontal margin, leaving the vertical position alone.
fn inset(area: Rect) -> Rect {
    Rect {
        x: area.x.saturating_add(MARGIN_X),
        width: area.width.saturating_sub(MARGIN_X * 2),
        ..area
    }
}

fn draw_test(frame: &mut Frame, area: Rect, app: &App) {
    if area.width == 0 || area.height == 0 {
        return;
    }

    let rendered = visible_lines(area, app);

    // Vertically center the block; the text itself stays left-aligned.
    let height = rendered.len() as u16;
    let block = Rect {
        y: area.y + area.height.saturating_sub(height) / 2,
        height,
        ..area
    };
    frame.render_widget(Paragraph::new(rendered), block);

    // The timer/word counter sits a couple of lines above the text.
    let status = Rect {
        y: block.y.saturating_sub(STATUS_GAP).max(area.y),
        height: 1,
        ..area
    };
    draw_status(frame, status, app);
}

/// The up-to-three wrapped lines around the current word, styled.
fn visible_lines(area: Rect, app: &App) -> Vec<Line<'static>> {
    let typing = app.typing();
    let lines = wrap(typing.words(), area.width as usize);
    let current_line = lines
        .iter()
        .position(|line| line.iter().any(|(index, _)| *index == typing.current()))
        .unwrap_or(0);

    // Keep the active line as the middle one.
    let visible = (area.height as usize).min(3);
    let offset = current_line
        .saturating_sub(1)
        .min(lines.len().saturating_sub(visible));

    lines
        .iter()
        .skip(offset)
        .take(visible)
        .map(|line| render_line(line, typing))
        .collect()
}

fn draw_status(frame: &mut Frame, area: Rect, app: &App) {
    let typing = app.typing();
    let text = match app.mode() {
        Mode::Time(limit) => {
            // Round up so the clock shows the full limit before the first key.
            let seconds = typing.remaining(limit).as_secs_f64().ceil() as u64;
            format!("{seconds}")
        }
        Mode::Words(total) => {
            let position = (typing.current() + 1).min(total);
            format!("{}s · {position}/{total}", typing.elapsed().as_secs())
        }
    };

    let line = Line::from(Span::styled(
        text,
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
    ));
    frame.render_widget(Paragraph::new(line), area);
}

/// Greedy word wrap. Each line is a list of `(word index, starting column)`.
fn wrap(words: &[String], width: usize) -> Vec<Vec<(usize, usize)>> {
    let mut lines = Vec::new();
    let mut line: Vec<(usize, usize)> = Vec::new();
    let mut column = 0usize;

    for (index, word) in words.iter().enumerate() {
        let len = word.chars().count();
        let needed = if line.is_empty() { len } else { len + 1 };
        if !line.is_empty() && column + needed > width {
            lines.push(std::mem::take(&mut line));
            column = 0;
        }
        if !line.is_empty() {
            column += 1;
        }
        line.push((index, column));
        column += len;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn render_line(line: &[(usize, usize)], typing: &Typing) -> Line<'static> {
    let words = typing.words();
    let mut cells: Vec<(char, Style)> = Vec::new();
    let mut caret = None;

    for (position, (index, _)) in line.iter().enumerate() {
        if *index == typing.current() {
            caret = Some(cells.len() + typing.typed(*index).len());
        }

        let word = &words[*index];
        let typed = typing.typed(*index);
        for (column, ch) in word.chars().enumerate() {
            // Mistakes show the expected letter, not what was typed.
            match typed.get(column) {
                Some(c) if *c == ch => cells.push((ch, correct_style())),
                Some(_) => cells.push((ch, wrong_style())),
                None => cells.push((ch, untyped_style())),
            }
        }
        // Overtyped characters have no expected letter, so show them as typed.
        for c in typed.iter().skip(word.chars().count()) {
            cells.push((*c, wrong_style()));
        }
        if position + 1 < line.len() {
            cells.push((' ', untyped_style()));
        }
    }

    // The caret sits on the next character to type, or on the space after a
    // word that has been typed in full.
    if let Some(caret) = caret {
        if caret < cells.len() {
            cells[caret].1 = cells[caret].1.add_modifier(Modifier::REVERSED);
        } else {
            cells.push((' ', Style::default().add_modifier(Modifier::REVERSED)));
        }
    }

    Line::from(spans_from_cells(cells))
}

fn spans_from_cells(cells: Vec<(char, Style)>) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut run = String::new();
    let mut run_style: Option<Style> = None;

    for (ch, style) in cells {
        if run_style != Some(style) {
            if let Some(previous) = run_style {
                spans.push(Span::styled(std::mem::take(&mut run), previous));
            }
            run_style = Some(style);
        }
        run.push(ch);
    }
    if let Some(style) = run_style {
        spans.push(Span::styled(run, style));
    }
    spans
}

fn draw_results(frame: &mut Frame, area: Rect, app: &App) {
    let stats = app.typing().stats();
    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(3),
        Constraint::Fill(1),
    ])
    .areas(area);

    let lines = vec![
        Line::from(Span::styled(
            format!("{:.0} wpm", stats.wpm),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )),
        Line::from(format!(
            "{:.0}% accuracy · {:.0} raw wpm",
            stats.accuracy, stats.raw_wpm
        )),
        Line::from(Span::styled(
            format!(
                "{:.1}s · {} correct · {} wrong",
                stats.elapsed.as_secs_f64(),
                stats.correct_chars,
                stats.incorrect_chars,
            ),
            Style::default().fg(DIM),
        )),
    ];

    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), middle);
}

#[cfg(test)]
mod tests {
    use ratatui::{Terminal, backend::TestBackend};

    use super::*;
    use crate::typing::Mode;

    fn screen_text(app: &App) -> String {
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| draw(frame, app)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    #[test]
    fn draws_words_and_counter() {
        let app = App::new(Mode::Words(100));
        let text = screen_text(&app);
        assert!(text.contains("1/100"), "word counter missing");
        assert!(
            text.contains(app.typing().words()[0].as_str()),
            "first word missing"
        );
    }

    #[test]
    fn words_start_at_the_left_margin() {
        let app = App::new(Mode::Words(50));
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let first = app.typing().words()[0].chars().next().unwrap();
        let found = (0..buffer.area.height).any(|y| {
            buffer
                .content()
                .get((y as usize) * buffer.area.width as usize + MARGIN_X as usize)
                .map(|cell| cell.symbol().starts_with(first))
                .unwrap_or(false)
        });
        assert!(found, "first word should start at the left margin");
    }

    #[test]
    fn timer_sits_two_lines_above_the_words() {
        let app = App::new(Mode::Words(50));
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal.draw(|frame| draw(frame, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let width = buffer.area.width as usize;
        let symbol_at = |x: usize, y: usize| buffer.content()[y * width + x].symbol().to_string();

        let is_letter = |y: usize| {
            symbol_at(MARGIN_X as usize, y)
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphabetic())
        };
        let is_digit = |y: usize| {
            symbol_at(MARGIN_X as usize, y)
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
        };

        let words_row = (0..24).find(|&y| is_letter(y)).expect("words row");
        let timer_row = (0..words_row).find(|&y| is_digit(y)).expect("timer row");
        assert_eq!(timer_row + STATUS_GAP as usize, words_row);
    }

    #[test]
    fn draws_results_after_finishing() {
        let mut app = App::new(Mode::Words(3));
        let words: Vec<String> = app.typing().words().to_vec();
        for word in words {
            for c in word.chars() {
                app.handle_key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(c),
                    crossterm::event::KeyModifiers::NONE,
                ));
            }
            app.handle_key(crossterm::event::KeyEvent::new(
                crossterm::event::KeyCode::Char(' '),
                crossterm::event::KeyModifiers::NONE,
            ));
        }
        assert!(app.typing().finished());

        let text = screen_text(&app);
        assert!(text.contains("wpm"));
        assert!(text.contains("accuracy"));
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn mistakes_show_the_expected_letter() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        typing.type_char('x');
        let line = render_line(&[(0, 0), (1, 4)], &typing);
        assert!(line_text(&line).starts_with("cat"));
        assert!(
            line.spans[0]
                .style
                .add_modifier
                .contains(Modifier::UNDERLINED),
            "mistake should be underlined"
        );
    }

    #[test]
    fn overtyped_letters_are_shown() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        for c in "catzz".chars() {
            typing.type_char(c);
        }
        let line = render_line(&[(0, 0), (1, 4)], &typing);
        assert!(line_text(&line).starts_with("catzz"));
    }

    #[test]
    fn wrap_keeps_words_intact() {
        let words: Vec<String> = ["alpha", "beta", "gamma", "delta"]
            .iter()
            .map(|w| w.to_string())
            .collect();
        let lines = wrap(&words, 12);
        for line in &lines {
            for (index, start) in line {
                assert!(*start + words[*index].len() <= 12 || line.len() == 1);
            }
        }
        // alpha beta (10 cols) fits, gamma (5) does not.
        assert_eq!(lines[0].len(), 2);
    }
}
