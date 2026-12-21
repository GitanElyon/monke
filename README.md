
<p align="center">
  <img src="assets/logo.svg" alt="Monke Logo" width="577">
</p>


A minimal, monkeytype-style typing test for the terminal, built with ratatui.

## What makes Monke different?

If you have been in the CLI space for a minute, you will know that there are 10s of competing standards for the best typing testers, so why make another?

Well, when I was looking around, every single option had either too much UI or not enough features or some aspect of it that drove me away, so I set out to make my own.

When setting out to create Monke, my goal was to create a terminal typing expirence with a MonkeyType adjacent philsophy and expirence but flavored terminal. Monke aims to bring every important feature from every typing test around the community in a simple aesethic minimalistic TUI package.

## Install

Via Nix (recommended):
```sh
nix profile install "github:GitanElyon/monke"
```

Via Cargo:
```sh
cargo install --locked monke
```

Or build from source:
```bash
git clone https://github.com/GitanElyon/monke.git
cd monke
cargo install --locked --path .
```

## Usage

```sh
monke                    # time mode, 30 seconds (default)
monke time               # time mode, 30 seconds
monke time --seconds=60  # time mode, 60 seconds (-s also works)
monke words              # words mode, 100 words
monke words --words=25   # words mode, 25 words (-w also works)
monke zen                # free typing, no prompts or limits
monke quotes             # type a quote (medium length by default)
monke quotes -l short    # short quote (--length=medium|long|thicc|all)
monke infinite           # endless words; Enter finishes
monke --version          # print the version
```

Each command takes its value as a flag (`monke time --seconds 60`), and
`monke time --help` / `monke words --help` show that command's options.
With no command, time mode runs. Word counts and time limits can also be
adjusted in the menu (`Esc`).

## Keys

| Key         | Action                             |
| ----------- | ---------------------------------- |
| `Tab`       | Toggle between words and time mode |
| `Up`/`Down` | Increase/decrease the count or time (outside the menu) |
| `Esc`       | Open/close the menu                |
| `↑`/`↓`     | Select a row (while the menu is open) |
| `←`/`→`     | Change the selected row (while the menu is open) |
| `Enter`     | Restart with new words; finish a zen or infinite test; in the menu, edit/activate the selected row |
| `G`         | Show/hide the WPM graph after finishing a test |
| `Ctrl+C`    | Quit                               |

## Disclaimer

While Monke aims to be a largely original typing expireng, it does MonkeyType as a soft upstream for features to come, and basic behaviour.

Word list taken from [monkeytypes word list](https://github.com/monkeytypegame/monkeytype/blob/master/frontend/static/languages).

