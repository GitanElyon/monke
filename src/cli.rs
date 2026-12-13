//! Command-line parsing.

use std::time::Duration;

use crate::app::{DEFAULT_TIME, DEFAULT_WORDS};
use crate::typing::Mode;

pub const HELP: &str = "\
monke - a terminal typing test

Usage: monke [OPTIONS]

Options:
  -w, --words[=N]  Words mode with N words (default: 100)
  -t, --time[=N]   Time mode for N seconds (default: 30)
  -h, --help       Show this help
      --version    Show the version

Keys:
  Esc        Open/close the menu; inside, Up/Down select a row,
             Left/Right change it, Enter edits or activates it
  Tab        Toggle between words and time mode
  Up/Down    Increase/decrease the word count or time
  Enter      Restart with new words
  Ctrl+C     Quit
";

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Run(Mode),
    Help,
    Version,
}

pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Action, String> {
    let mut mode = None;

    for arg in args {
        match arg.as_str() {
            "-h" | "--help" => return Ok(Action::Help),
            "--version" => return Ok(Action::Version),
            "-w" | "--words" => mode = Some(Mode::Words(DEFAULT_WORDS)),
            "-t" | "--time" => mode = Some(Mode::Time(Duration::from_secs(DEFAULT_TIME))),
            _ => {
                if let Some(value) = arg
                    .strip_prefix("-w=")
                    .or_else(|| arg.strip_prefix("--words="))
                {
                    mode = Some(Mode::Words(parse_count(value)?));
                } else if let Some(value) = arg
                    .strip_prefix("-t=")
                    .or_else(|| arg.strip_prefix("--time="))
                {
                    mode = Some(Mode::Time(Duration::from_secs(parse_seconds(value)?)));
                } else if arg.parse::<u64>().is_ok() {
                    return Err(format!("values must be attached: use -w={arg} or -t={arg}"));
                } else {
                    return Err(format!("unknown argument: {arg}"));
                }
            }
        }
    }

    Ok(Action::Run(
        mode.unwrap_or(Mode::Time(Duration::from_secs(DEFAULT_TIME))),
    ))
}

fn parse_count(value: &str) -> Result<usize, String> {
    match value.parse::<usize>() {
        Ok(count) if count > 0 => Ok(count),
        _ => Err(format!("invalid word count: {value}")),
    }
}

fn parse_seconds(value: &str) -> Result<u64, String> {
    match value.parse::<u64>() {
        Ok(secs) if secs > 0 => Ok(secs),
        _ => Err(format!("invalid time: {value}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_args(args: &[&str]) -> Result<Action, String> {
        parse(args.iter().map(|arg| arg.to_string()))
    }

    #[test]
    fn defaults_to_time() {
        assert_eq!(
            parse_args(&[]).unwrap(),
            Action::Run(Mode::Time(Duration::from_secs(30)))
        );
    }

    #[test]
    fn mode_without_a_value_uses_its_default() {
        assert_eq!(parse_args(&["-w"]).unwrap(), Action::Run(Mode::Words(100)));
        assert_eq!(
            parse_args(&["-t"]).unwrap(),
            Action::Run(Mode::Time(Duration::from_secs(30)))
        );
    }

    #[test]
    fn mode_with_a_value() {
        assert_eq!(
            parse_args(&["-w=25"]).unwrap(),
            Action::Run(Mode::Words(25))
        );
        assert_eq!(
            parse_args(&["-t=60"]).unwrap(),
            Action::Run(Mode::Time(Duration::from_secs(60)))
        );
        assert_eq!(
            parse_args(&["--words=7"]).unwrap(),
            Action::Run(Mode::Words(7))
        );
        assert_eq!(
            parse_args(&["--time=90"]).unwrap(),
            Action::Run(Mode::Time(Duration::from_secs(90)))
        );
    }

    #[test]
    fn rejects_detached_values() {
        assert!(parse_args(&["-w", "25"]).is_err());
        assert!(parse_args(&["--time", "60"]).is_err());
    }

    #[test]
    fn last_mode_wins() {
        assert_eq!(
            parse_args(&["-w=5", "-t=10"]).unwrap(),
            Action::Run(Mode::Time(Duration::from_secs(10)))
        );
        assert_eq!(
            parse_args(&["-t=10", "-w=5"]).unwrap(),
            Action::Run(Mode::Words(5))
        );
    }

    #[test]
    fn rejects_bad_values() {
        assert!(parse_args(&["-w=0"]).is_err());
        assert!(parse_args(&["-t=nope"]).is_err());
        assert!(parse_args(&["-w="]).is_err());
        assert!(parse_args(&["--bogus"]).is_err());
    }

    #[test]
    fn help_is_recognized() {
        assert_eq!(parse_args(&["--help"]).unwrap(), Action::Help);
        assert_eq!(parse_args(&["-h"]).unwrap(), Action::Help);
    }

    #[test]
    fn version_is_recognized() {
        assert_eq!(parse_args(&["--version"]).unwrap(), Action::Version);
    }
}
