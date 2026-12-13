mod app;
mod cli;
mod layout;
mod typing;
mod ui;
mod words;

use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};

use crate::typing::Mode;

fn main() -> std::io::Result<()> {
    let mode = cli::parse();

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, mode);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, mode: Mode) -> std::io::Result<()> {
    let mut app = app::App::new(mode);

    loop {
        terminal.draw(|frame| ui::draw(frame, &app))?;

        if event::poll(Duration::from_millis(50))?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            app.handle_key(key);
        }

        app.tick();

        if app.quit {
            break;
        }
    }

    Ok(())
}
