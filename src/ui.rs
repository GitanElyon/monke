//! Rendering: a mostly blank terminal, the words, and a timer.

use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{Axis, Block, Chart, Clear, Dataset, GraphType, Paragraph},
};

use crate::app::{App, MenuRow};
use crate::layout::{MARGIN_X, wrap};
use crate::typing::{Mode, Typing};

/// The ASCII logo shown at the top of the escape menu.
const LOGO: &str = include_str!("../assets/logo.txt");

const ACCENT: Color = Color::Rgb(0xE2, 0xB7, 0x14);
const UNTYPED: Color = Color::DarkGray;
const CORRECT: Color = Color::White;
const WRONG: Color = Color::LightRed;
const EXTRA: Color = Color::Red;
const DIM: Color = Color::DarkGray;

/// Blank lines between the timer and the first line of text.
const STATUS_GAP: u16 = 2;

fn untyped_style() -> Style {
    Style::default().fg(UNTYPED)
}

fn correct_style() -> Style {
    Style::default().fg(CORRECT)
}

/// A wrong letter while the word is still active: red, no underline yet.
fn wrong_style() -> Style {
    Style::default().fg(WRONG)
}

/// Letters typed past the end of a word: monkeytype uses a darker error tone.
fn extra_style() -> Style {
    Style::default().fg(EXTRA)
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = inset(frame.area());
    if app.typing().finished() {
        draw_results(frame, area, app);
    } else {
        draw_test(frame, area, app);
    }
    if app.menu_open() {
        draw_menu(frame, frame.area(), app);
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

    let rendered = visible_lines(area, app.typing());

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
fn visible_lines(area: Rect, typing: &Typing) -> Vec<Line<'static>> {
    let width = area.width as usize;
    // Overtyped words take up more room than their target text, so the
    // following words reflow as extras are typed.
    let lengths: Vec<usize> = (0..typing.words().len())
        .map(|index| {
            typing.words()[index]
                .chars()
                .count()
                .max(typing.typed(index).len())
        })
        .collect();
    let lines = wrap(&lengths, width);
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
        .map(|line| render_line(line, typing, width))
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
        Mode::Quotes(_) => {
            let total = typing.words().len();
            let position = (typing.current() + 1).min(total);
            format!("{}s · {position}/{total}", typing.elapsed().as_secs())
        }
        // Zen and infinite count up with no limit.
        Mode::Zen | Mode::Infinite => format!("{}s", typing.elapsed().as_secs()),
    };

    let mut spans = vec![Span::styled(
        text,
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
    )];
    // Before the first keystroke, discreetly name the mode next to the
    // counter; once typing starts it disappears.
    if !typing.started() {
        spans.push(Span::styled(
            format!(" · {}", app.mode().name()),
            Style::default().fg(DIM),
        ));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn render_line(line: &[(usize, usize)], typing: &Typing, width: usize) -> Line<'static> {
    let words = typing.words();
    let mut cells: Vec<(char, Style)> = Vec::new();
    let mut caret = None;

    for (position, (index, _)) in line.iter().enumerate() {
        if *index == typing.current() {
            caret = Some(cells.len() + typing.typed(*index).len());
        }

        let word = &words[*index];
        let typed = typing.typed(*index);
        // Once a word is behind the caret, any mismatch marks the whole word.
        let committed_incorrect = *index < typing.current() && !typing.word_correct(*index);

        let mut letters: Vec<(char, Style)> = Vec::new();
        for (column, ch) in word.chars().enumerate() {
            // Mistakes show the expected letter, not what was typed.
            match typed.get(column) {
                Some(c) if *c == ch => letters.push((ch, correct_style())),
                Some(_) => letters.push((ch, wrong_style())),
                None => letters.push((ch, untyped_style())),
            }
        }
        // Overtyped characters have no expected letter, so show them as typed.
        for c in typed.iter().skip(word.chars().count()) {
            letters.push((*c, extra_style()));
        }

        if committed_incorrect {
            for (_, style) in letters.iter_mut() {
                *style = style
                    .add_modifier(Modifier::UNDERLINED)
                    .underline_color(WRONG);
            }
        }

        // Never run past the right edge of the line.
        let room = width.saturating_sub(cells.len());
        cells.extend(letters.into_iter().take(room));

        if position + 1 < line.len() && cells.len() < width {
            cells.push((' ', untyped_style()));
        }
    }

    // The caret sits on the next character to type, or on the space after a
    // word that has been typed in full.
    if let Some(caret) = caret {
        let caret = caret.min(cells.len());
        if caret < cells.len() {
            cells[caret].1 = cells[caret].1.add_modifier(Modifier::REVERSED);
        } else if cells.len() < width {
            cells.push((' ', Style::default().add_modifier(Modifier::REVERSED)));
        } else if let Some(last) = cells.last_mut() {
            last.1 = last.1.add_modifier(Modifier::REVERSED);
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

/// Round a maximum WPM up to a clean y-axis ceiling.
fn nice_max(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 10.0;
    }
    let step = if value <= 100.0 {
        10.0
    } else if value <= 500.0 {
        50.0
    } else {
        100.0
    };
    ((value / step).ceil() * step).max(10.0)
}

fn draw_results(frame: &mut Frame, area: Rect, app: &App) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let stats = app.typing().stats();
    let samples = app.typing().wpm_history();
    let show_graph = app.graph_open() && !samples.is_empty() && area.height >= 11;

    let chart_width = area.width.min(60);
    // Extra chart rows for the x-axis line and its labels.
    let graph_rows = if show_graph {
        (area.height as usize).saturating_sub(8).clamp(3, 8)
    } else {
        0
    };
    let chart_height = graph_rows as u16 + 2;

    let results_height = if show_graph { 6 + chart_height } else { 4 };
    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(results_height),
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

    let hint = if show_graph {
        "g hide graph · enter restart"
    } else {
        "g graph · enter restart"
    };

    if show_graph {
        let [stats_area, hint_area, _, title_area, chart_area] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(1),
            Constraint::Length(chart_height),
        ])
        .areas(middle);

        frame.render_widget(
            Paragraph::new(lines).alignment(Alignment::Center),
            stats_area,
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(hint, Style::default().fg(DIM))))
                .alignment(Alignment::Center),
            hint_area,
        );

        let max = nice_max(
            samples
                .iter()
                .copied()
                .filter(|value| value.is_finite())
                .fold(0.0, f64::max),
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                "wpm over time",
                Style::default().fg(DIM),
            )))
            .alignment(Alignment::Center),
            title_area,
        );

        let points: Vec<(f64, f64)> = samples
            .iter()
            .enumerate()
            .map(|(index, &wpm)| ((index + 1) as f64, wpm))
            .collect();
        let x_end = samples.len() as f64;
        let datasets = vec![
            Dataset::default()
                .marker(Marker::Braille)
                .graph_type(GraphType::Line)
                .style(Style::default().fg(ACCENT))
                .data(&points),
        ];
        let label_style = Style::default().fg(DIM);
        let x_labels = vec![
            Line::from(Span::styled("0s", label_style)),
            Line::from(Span::styled(format!("{}s", samples.len()), label_style)),
        ];
        let y_labels = vec![
            Line::from(Span::styled("0".to_string(), label_style)),
            Line::from(Span::styled(format!("{:.0}", max / 2.0), label_style)),
            Line::from(Span::styled(format!("{:.0}", max), label_style)),
        ];
        let chart = Chart::new(datasets)
            .x_axis(
                Axis::default()
                    .style(label_style)
                    .bounds([0.0, x_end.max(1.0)])
                    .labels(x_labels)
                    .labels_alignment(Alignment::Center),
            )
            .y_axis(
                Axis::default()
                    .style(label_style)
                    .bounds([0.0, max])
                    .labels(y_labels)
                    .labels_alignment(Alignment::Right),
            );

        let chart_x = area.x + area.width.saturating_sub(chart_width) / 2;
        let chart_rect = Rect {
            x: chart_x,
            width: chart_width,
            ..chart_area
        };
        frame.render_widget(chart, chart_rect);
    } else {
        let [stats_area, hint_area] =
            Layout::vertical([Constraint::Length(3), Constraint::Length(1)]).areas(middle);
        frame.render_widget(
            Paragraph::new(lines).alignment(Alignment::Center),
            stats_area,
        );
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(hint, Style::default().fg(DIM))))
                .alignment(Alignment::Center),
            hint_area,
        );
    }
}

/// The escape menu: the logo, the current settings, and the version.
fn draw_menu(frame: &mut Frame, area: Rect, app: &App) {
    let logo: Vec<&str> = LOGO.lines().collect();
    let rows = menu_rows(app);
    let hint = if app.menu_editing().is_some() {
        "type value · enter confirm · esc cancel"
    } else {
        "↑↓ select · ←→ change · enter edit · esc close"
    };

    let row_width = rows
        .iter()
        .map(|row| row.label.len() + 2 + row.value.len())
        .max()
        .unwrap_or(0);
    let content_width = logo
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0)
        .max(row_width)
        .max(hint.len());
    let width = (content_width as u16 + 6).min(area.width);
    let height = (logo.len() + rows.len() + 5).min(area.height as usize) as u16;

    let [_, middle, _] = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(height),
        Constraint::Fill(1),
    ])
    .areas(area);
    let [_, menu, _] = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(width),
        Constraint::Fill(1),
    ])
    .areas(middle);

    frame.render_widget(Clear, menu);
    let block = Block::bordered().border_style(Style::default().fg(DIM));
    let inner = block.inner(menu);
    frame.render_widget(block, menu);

    let [logo_area, _, rows_area, _, hint_area] = Layout::vertical([
        Constraint::Length(logo.len() as u16),
        Constraint::Length(1),
        Constraint::Min(rows.len() as u16),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    let logo_width = logo
        .iter()
        .map(|line| line.chars().count())
        .max()
        .unwrap_or(0);
    let logo_lines: Vec<Line> = logo
        .iter()
        .map(|line| {
            // Pad so every row is the same width and the glyphs line up
            // when the block is centered.
            let padded = format!("{line:<logo_width$}");
            Line::from(Span::styled(
                padded,
                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
            ))
        })
        .collect();
    frame.render_widget(
        Paragraph::new(logo_lines).alignment(Alignment::Center),
        logo_area,
    );

    let editing = app.menu_editing();
    let row_lines: Vec<Line> = rows
        .iter()
        .map(|row| {
            let selected = row.kind == Some(app.menu_row());
            let (label_style, value_style, value) = if selected && editing.is_some() {
                // The value being edited, with a text cursor.
                let buffer = editing.unwrap_or("");
                (
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    format!("{buffer}_"),
                )
            } else if selected {
                (
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                    Style::default().fg(CORRECT).add_modifier(Modifier::BOLD),
                    row.value.clone(),
                )
            } else {
                (
                    Style::default().fg(DIM),
                    Style::default().fg(CORRECT),
                    row.value.clone(),
                )
            };
            Line::from(vec![
                Span::styled(format!("{:<12}", row.label), label_style),
                Span::styled(value, value_style),
            ])
        })
        .collect();
    let rows_area = Rect {
        x: rows_area.x + 2,
        width: rows_area.width.saturating_sub(4),
        ..rows_area
    };
    frame.render_widget(Paragraph::new(row_lines), rows_area);

    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(hint, Style::default().fg(DIM))))
            .alignment(Alignment::Center),
        hint_area,
    );
}

/// One displayed menu row; `kind` is `None` for the informational version row.
struct MenuRowData {
    label: &'static str,
    value: String,
    kind: Option<MenuRow>,
}

fn menu_rows(app: &App) -> Vec<MenuRowData> {
    let (mode, label, value) = match app.mode() {
        Mode::Time(limit) => ("time", "time", format!("{}s", limit.as_secs())),
        Mode::Words(count) => ("words", "words", count.to_string()),
        Mode::Zen => ("zen", "value", "—".to_string()),
        Mode::Quotes(length) => ("quotes", "length", length.as_str().to_string()),
        Mode::Infinite => ("infinite", "value", "—".to_string()),
    };
    let on_off = |enabled: bool| {
        if !app.supports_word_transforms() {
            "—".to_string()
        } else if enabled {
            "on".to_string()
        } else {
            "off".to_string()
        }
    };
    vec![
        MenuRowData {
            label: "mode",
            value: mode.to_string(),
            kind: Some(MenuRow::Mode),
        },
        MenuRowData {
            label,
            value,
            kind: Some(MenuRow::Value),
        },
        MenuRowData {
            label: "wordlist",
            value: app.word_list_name().to_string(),
            kind: Some(MenuRow::Wordlist),
        },
        MenuRowData {
            label: "punctuation",
            value: on_off(app.punctuation()),
            kind: Some(MenuRow::Punctuation),
        },
        MenuRowData {
            label: "numbers",
            value: on_off(app.numbers()),
            kind: Some(MenuRow::Numbers),
        },
        MenuRowData {
            label: "version",
            value: env!("CARGO_PKG_VERSION").to_string(),
            kind: None,
        },
    ]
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
    fn mode_indicator_shows_until_typing_starts() {
        let mut app = App::new(Mode::Zen);
        assert!(screen_text(&app).contains("· zen"), "indicator missing");

        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('a'),
            crossterm::event::KeyModifiers::NONE,
        ));
        assert!(
            !screen_text(&app).contains("· zen"),
            "indicator should disappear once typing starts"
        );
    }

    #[test]
    fn draws_the_menu_over_the_test() {
        let mut app = App::new(Mode::Time(std::time::Duration::from_secs(30)));
        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Esc,
            crossterm::event::KeyModifiers::NONE,
        ));
        let text = screen_text(&app);
        assert!(text.contains("mode"));
        assert!(text.contains("30s"));
        assert!(text.contains("wordlist"));
        assert!(text.contains("english"));
        assert!(text.contains("punctuation"));
        assert!(text.contains("numbers"));
        assert!(text.contains("off"));
        assert!(text.contains(env!("CARGO_PKG_VERSION")));
        assert!(text.contains("esc close"));
        assert!(text.contains("enter edit"));
        assert!(text.contains(LOGO.lines().next().unwrap()));
    }

    #[test]
    fn menu_shows_dashes_for_transforms_in_zen_and_quotes() {
        let row_value = |app: &App, label: &str| {
            menu_rows(app)
                .into_iter()
                .find(|row| row.label == label)
                .unwrap()
                .value
        };
        for mode in [Mode::Zen, Mode::Quotes(crate::typing::QuoteLength::Medium)] {
            let app = App::new(mode);
            assert_eq!(row_value(&app, "punctuation"), "—");
            assert_eq!(row_value(&app, "numbers"), "—");
        }
        let app = App::new(Mode::Infinite);
        assert_eq!(row_value(&app, "punctuation"), "off");
        assert_eq!(row_value(&app, "numbers"), "off");
    }

    #[test]
    fn menu_shows_the_value_being_edited() {
        let mut app = App::new(Mode::Time(std::time::Duration::from_secs(30)));
        let press = |app: &mut App, code: crossterm::event::KeyCode| {
            app.handle_key(crossterm::event::KeyEvent::new(
                code,
                crossterm::event::KeyModifiers::NONE,
            ));
        };
        press(&mut app, crossterm::event::KeyCode::Esc);
        press(&mut app, crossterm::event::KeyCode::Down); // value row
        press(&mut app, crossterm::event::KeyCode::Enter);
        press(&mut app, crossterm::event::KeyCode::Char('4'));
        press(&mut app, crossterm::event::KeyCode::Char('5'));

        let text = screen_text(&app);
        assert!(text.contains("45_"), "edit buffer with cursor missing");
        assert!(text.contains("enter confirm"));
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

    fn finish_typing(app: &mut App) {
        let words: Vec<String> = app.typing().words().to_vec();
        for (index, word) in words.into_iter().enumerate() {
            if index > 0 {
                app.handle_key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(' '),
                    crossterm::event::KeyModifiers::NONE,
                ));
            }
            for c in word.chars() {
                app.handle_key(crossterm::event::KeyEvent::new(
                    crossterm::event::KeyCode::Char(c),
                    crossterm::event::KeyModifiers::NONE,
                ));
            }
        }
    }

    fn has_braille(text: &str) -> bool {
        text.chars().any(|c| ('\u{2800}'..='\u{28FF}').contains(&c))
    }

    #[test]
    fn graph_is_hidden_by_default_and_toggles_with_g() {
        let mut app = App::new(Mode::Words(3));
        finish_typing(&mut app);
        assert!(app.typing().finished());

        let hidden = screen_text(&app);
        assert!(!has_braille(&hidden), "graph should be hidden by default");
        assert!(hidden.contains("g graph"));

        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('g'),
            crossterm::event::KeyModifiers::NONE,
        ));
        let shown = screen_text(&app);
        let samples = app.typing().wpm_history();
        assert!(has_braille(&shown), "graph should render braille cells");
        assert!(shown.contains("hide graph"));
        assert!(shown.contains("wpm over time"));
        assert!(shown.contains("└"), "axes missing");
        assert!(
            shown.contains(&format!("{}s", samples.len())),
            "x-axis end label missing"
        );
        let max = nice_max(samples.into_iter().fold(0.0, f64::max));
        assert!(
            shown.contains(&format!("{max:.0}")),
            "y-axis top label {max} missing"
        );
        assert!(
            shown.contains(&format!("{:.0}", max / 2.0)),
            "y-axis middle label missing"
        );

        app.handle_key(crossterm::event::KeyEvent::new(
            crossterm::event::KeyCode::Char('g'),
            crossterm::event::KeyModifiers::NONE,
        ));
        assert!(!has_braille(&screen_text(&app)));
    }

    fn line_text(line: &Line<'_>) -> String {
        line.spans
            .iter()
            .map(|span| span.content.as_ref())
            .collect()
    }

    #[test]
    fn graph_y_axis_scales_to_clean_steps() {
        assert_eq!(nice_max(0.0), 10.0);
        assert_eq!(nice_max(47.0), 50.0);
        assert_eq!(nice_max(50.0), 50.0);
        assert_eq!(nice_max(51.0), 60.0);
        assert_eq!(nice_max(120.0), 150.0);
    }

    #[test]
    fn mistakes_show_the_expected_letter_in_red() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        typing.type_char('x');
        let line = render_line(&[(0, 0), (1, 4)], &typing, 80);
        assert!(line_text(&line).starts_with("cat"));
        assert_eq!(line.spans[0].style.fg, Some(Color::LightRed));
        // The underline only appears once the word is committed.
        assert!(
            !line.spans[0]
                .style
                .add_modifier
                .contains(Modifier::UNDERLINED)
        );
    }

    #[test]
    fn committed_mistakes_underline_the_whole_word() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        typing.type_char('c');
        typing.type_char('x'); // one wrong letter...
        typing.space(); // ...commits the word

        let line = render_line(&[(0, 0), (1, 4)], &typing, 80);
        let underlined = |span: &Span<'_>| span.style.add_modifier.contains(Modifier::UNDERLINED);

        // Every letter of the word is underlined, right or wrong.
        for span in line.spans.iter().take(3) {
            assert!(underlined(span), "{:?} should be underlined", span.content);
            assert_eq!(span.style.underline_color, Some(Color::LightRed));
        }
        // But not the space or the next word.
        assert!(!underlined(&line.spans[3]));
        assert!(line.spans[4..].iter().all(|span| !underlined(span)));
    }

    #[test]
    fn correctly_typed_words_stay_clean() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        for c in "cat".chars() {
            typing.type_char(c);
        }
        typing.space();
        let line = render_line(&[(0, 0), (1, 4)], &typing, 80);
        assert!(
            line.spans
                .iter()
                .all(|span| !span.style.add_modifier.contains(Modifier::UNDERLINED))
        );
    }

    #[test]
    fn overtyped_words_wrap_to_the_next_line() {
        let mut typing = Typing::new(vec!["aaaa".into(), "bbbb".into()]);
        // "aaaa bbbb" fits in 9 columns; two extra letters push it over 10.
        for c in "aaaazz".chars() {
            typing.type_char(c);
        }
        let lines = visible_lines(Rect::new(0, 0, 10, 10), &typing);
        assert!(line_text(&lines[0]).starts_with("aaaazz"));
        assert!(line_text(&lines[1]).starts_with("bbbb"));
    }

    #[test]
    fn overtyped_letters_are_shown() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        for c in "catzz".chars() {
            typing.type_char(c);
        }
        let line = render_line(&[(0, 0), (1, 4)], &typing, 80);
        assert!(line_text(&line).starts_with("catzz"));
    }

    #[test]
    fn extras_cap_at_the_line_end() {
        let mut typing = Typing::new(vec!["cat".into(), "dog".into()]);
        for c in "catzzz".chars() {
            typing.type_char(c);
        }
        let line = render_line(&[(0, 0)], &typing, 5);
        assert_eq!(line_text(&line), "catzz");
    }
}
