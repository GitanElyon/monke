mod app;
mod cli;
mod common;
mod layout;
mod typing;
mod ui;
mod words;

use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};

use crate::cli::Action;
use crate::typing::Mode;

fn main() -> std::io::Result<()> {
    let action = match cli::parse(std::env::args().skip(1)) {
        Ok(action) => action,
        Err(message) => {
            eprintln!("error: {message}");
            eprintln!("try 'monke --help'");
            std::process::exit(2);
        }
    };
    let mode = match action {
        Action::Help => {
            print!("{}", cli::HELP);
            return Ok(());
        }
        Action::Version => {
            println!("monke {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Action::Run(mode) => mode,
    };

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
