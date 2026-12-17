//! Command-line parsing: `monke <command> [args]`, defined with clap.
//!
//! With no command, the default is time mode. Each command's value is a
//! flag (`monke time --seconds 60`, `monke words --words 25`) rather than a
//! bare positional, and more commands (coding, freewrite) can be added
//! later without disturbing the existing ones.

use std::time::Duration;

use clap::{Parser, Subcommand};

use crate::app::{DEFAULT_TIME, DEFAULT_WORDS};
use crate::typing::{Mode, QuoteLength};

/// Bounds accepted on the command line, matching the values the settings
/// menu's numeric editor allows.
const MAX_TIME_SECS: i64 = 86_400;
const MAX_WORDS: i64 = 10_000;

const AFTER_HELP: &str = "\
Keys:
  Esc        Open/close the menu; inside, Up/Down select a row,
             Left/Right change it, Enter edits or activates it
  Tab        Toggle between words and time mode
  Up/Down    Increase/decrease the word count or time
  Enter      Restart with new words; finish a zen or infinite test
  Ctrl+C     Quit";

#[derive(Parser, Debug)]
#[command(name = "monke", version, about = "A terminal typing test", after_help = AFTER_HELP)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Time mode: type as many words as you can before the timer runs out
    Time {
        /// Seconds to type for
        #[arg(
            short = 's',
            long = "seconds",
            value_name = "SECS",
            default_value_t = DEFAULT_TIME as i64,
            value_parser = clap::value_parser!(i64).range(1..=MAX_TIME_SECS)
        )]
        seconds: i64,
    },
    /// Words mode: type a fixed number of words as fast as you can
    Words {
        /// Number of words to type
        #[arg(
            short = 'w',
            long = "words",
            alias = "count",
            short_alias = 'c',
            value_name = "N",
            default_value_t = DEFAULT_WORDS as i64,
            value_parser = clap::value_parser!(i64).range(1..=MAX_WORDS)
        )]
        words: i64,
    },
    /// Zen mode: type freely with no prompts or limits; Enter finishes
    Zen,
    /// Quotes mode: type a quote of the chosen length
    Quotes {
        /// Quote length to type
        #[arg(
            short = 'l',
            long = "length",
            value_name = "LENGTH",
            default_value = "medium",
            value_parser = ["short", "medium", "long", "thicc", "all"]
        )]
        length: String,
    },
    /// Infinite mode: an endless stream of words; Enter finishes
    Infinite,
}

impl Cli {
    fn mode(self) -> Mode {
        match self.command {
            Some(Command::Time { seconds }) => Mode::Time(Duration::from_secs(seconds as u64)),
            Some(Command::Words { words }) => Mode::Words(words as usize),
            Some(Command::Zen) => Mode::Zen,
            Some(Command::Quotes { length }) => {
                Mode::Quotes(QuoteLength::from_name(&length).unwrap_or(QuoteLength::Medium))
            }
            Some(Command::Infinite) => Mode::Infinite,
            None => Mode::Time(Duration::from_secs(DEFAULT_TIME)),
        }
    }
}

/// Parse the process arguments. `--help`, `--version`, and parse errors are
/// handled by clap itself (printing and exiting), as is conventional.
pub fn parse() -> Mode {
    match Cli::try_parse() {
        Ok(cli) => cli.mode(),
        Err(error) => error.exit(),
    }
}

#[cfg(test)]
fn parse_args(args: &[&str]) -> Result<Mode, String> {
    Cli::try_parse_from(std::iter::once("monke").chain(args.iter().copied()))
        .map(Cli::mode)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::error::ErrorKind;

    #[test]
    fn defaults_to_time() {
        assert_eq!(
            parse_args(&[]).unwrap(),
            Mode::Time(Duration::from_secs(30))
        );
    }

    #[test]
    fn time_subcommand() {
        assert_eq!(
            parse_args(&["time"]).unwrap(),
            Mode::Time(Duration::from_secs(30))
        );
        assert_eq!(
            parse_args(&["time", "--seconds", "60"]).unwrap(),
            Mode::Time(Duration::from_secs(60))
        );
        assert_eq!(
            parse_args(&["time", "-s", "45"]).unwrap(),
            Mode::Time(Duration::from_secs(45))
        );
        assert_eq!(
            parse_args(&["time", "--seconds=90"]).unwrap(),
            Mode::Time(Duration::from_secs(90))
        );
    }

    #[test]
    fn words_subcommand() {
        assert_eq!(parse_args(&["words"]).unwrap(), Mode::Words(100));
        assert_eq!(
            parse_args(&["words", "--words", "25"]).unwrap(),
            Mode::Words(25)
        );
        assert_eq!(parse_args(&["words", "-w", "10"]).unwrap(), Mode::Words(10));
        assert_eq!(parse_args(&["words", "--words=7"]).unwrap(), Mode::Words(7));
        // The --count/-c aliases mean the same thing.
        assert_eq!(
            parse_args(&["words", "--count", "5"]).unwrap(),
            Mode::Words(5)
        );
        assert_eq!(parse_args(&["words", "-c", "5"]).unwrap(), Mode::Words(5));
    }

    #[test]
    fn rejects_bad_input() {
        // Values are flags, not bare positionals.
        assert!(parse_args(&["time", "60"]).is_err());
        assert!(parse_args(&["words", "25"]).is_err());
        // Out of range.
        assert!(parse_args(&["time", "--seconds", "0"]).is_err());
        assert!(parse_args(&["time", "--seconds", "86401"]).is_err());
        assert!(parse_args(&["words", "--words", "0"]).is_err());
        assert!(parse_args(&["words", "--words", "10001"]).is_err());
        assert!(parse_args(&["words", "--words", "nope"]).is_err());
        // Future commands are not implemented yet.
        assert!(parse_args(&["coding"]).is_err());
        assert!(parse_args(&["freewrite"]).is_err());
        // The old flag styles are gone.
        assert!(parse_args(&["-m=w"]).is_err());
        assert!(parse_args(&["--mode=words"]).is_err());
        assert!(parse_args(&["-w"]).is_err());
        assert!(parse_args(&["--bogus"]).is_err());
        assert!(parse_args(&["time", "--bogus"]).is_err());
    }

    #[test]
    fn zen_subcommand() {
        assert_eq!(parse_args(&["zen"]).unwrap(), Mode::Zen);
    }

    #[test]
    fn quotes_subcommand() {
        assert_eq!(
            parse_args(&["quotes"]).unwrap(),
            Mode::Quotes(QuoteLength::Medium)
        );
        assert_eq!(
            parse_args(&["quotes", "--length", "short"]).unwrap(),
            Mode::Quotes(QuoteLength::Short)
        );
        assert_eq!(
            parse_args(&["quotes", "-l", "all"]).unwrap(),
            Mode::Quotes(QuoteLength::All)
        );
        assert_eq!(
            parse_args(&["quotes", "--length=thicc"]).unwrap(),
            Mode::Quotes(QuoteLength::Thicc)
        );
        assert!(parse_args(&["quotes", "--length", "huge"]).is_err());
    }

    #[test]
    fn infinite_subcommand() {
        assert_eq!(parse_args(&["infinite"]).unwrap(), Mode::Infinite);
        assert!(parse_args(&["infinite", "--bogus"]).is_err());
    }

    #[test]
    fn help_and_version_are_clap_level() {
        let help = Cli::try_parse_from(["monke", "--help"]).unwrap_err();
        assert_eq!(help.kind(), ErrorKind::DisplayHelp);
        let version = Cli::try_parse_from(["monke", "--version"]).unwrap_err();
        assert_eq!(version.kind(), ErrorKind::DisplayVersion);
    }
}
