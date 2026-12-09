# Monke

A minimal, monkeytype-style typing test for the terminal, built with [ratatui]. The word list is monkeytype's `english_1k`: the 1,000 most common English words.

## Install

Via Nix (recommended):
```sh
nix profile install "github:GitanElyon/monke"
```

## Usage

```sh
monke               # time mode, 30 seconds (the default)
monke -t            # time mode, 30 seconds
monke -t=60         # time mode, 60 seconds
monke -w            # words mode, 100 words
monke -w=25         # words mode, 25 words
monke --words=50    # --words=N and --time=N also work
```

Values must be attached with `=`: `-w=25`, not `-w 25`. If both `--words` and `--time` are given, the last one wins. `--help` shows the options and key bindings.

## Keys

| Key         | Action                             |
| ----------- | ---------------------------------- |
| `Tab`       | Toggle between words and time mode |
| `Up`/`Down` | Increase/decrease the count or time |
| `Enter`     | Restart with new words             |
| `Esc`       | Quit                               |
| `Ctrl+C`    | Quit                               |

## Disclaimer

The goal of Monke is to mimic MonkeyTypes expirence with a minimalistic TUI spin on things.

Word list taken from [monkeytypes word list](https://github.com/monkeytypegame/monkeytype/blob/master/frontend/static/languages).

