# glisr

glisr is lighterpack in the terminal: a gear closet and packing lists for hiking and bikepacking.
It shows the items of a list by category, the weight totals and a bar chart per category. It
uses the shared screen frame of `tuilibr`. glisr needs no network and no login.

**Status:** glisr is in development and has no release. The TUI, the edits, the vim moves, the
chart, the import and the export work. `docs/PLAN.md` holds the plan.

## Data

glisr keeps the closet and the lists in one SQLite file, `~/.local/share/glisr/glisr.sqlite3`.
The file is the only copy of your data. `glisr export --all <dir>` writes every list as a
lighterpack CSV for a backup.

glisr imports the CSV export of [lighterpack](https://lighterpack.com/). Weights are grams only.

## Install

You need macOS on Apple Silicon, Rust (through rustup) and just. The terminal needs a Nerd Font
for the flag glyphs. Ghostty and kitty include the symbols.

```sh
brew install rustup just
git clone https://codeberg.org/webgefrickel/glisr.git
cd glisr
just install
```

glisr builds against the library crate `tuilibr`, which must sit next to it as `../tuilibr`.
The crate is not public today, so the build works only with access to it.

`just install` builds a release binary and copies it to `~/.local/bin/glisr`. Set `PREFIX` to
install into another prefix. `just uninstall` removes the binary again.

## Usage

- `glisr` starts the TUI. `?` shows the keys.
- `glisr import <file.csv> [--name NAME]` imports a lighterpack export as a new list. Close the
  TUI first: the TUI loads the database once at the start.
- `glisr export <list> [--out FILE]` writes a list as a lighterpack CSV.
- `glisr export --all <dir>` writes every list into a directory.
- `glisr list` prints the lists with their weights. The starred lists come first.
- `glisr paths` shows where glisr keeps its files.

The closet holds kinds of gear, for example clothing, shelter or cooking gear. A list sorts its
rows by function or by place, for example `Cockpit` or `Left pannier`. The import puts each new
item into the closet category `Unsorted`. Sort it from there with `c` in the closet.

## Configuration

glisr reads its configuration from `~/.config/glisr/config.toml`. All keys are optional:

```toml
layout = "maximal"      # maximal (rounded boxes, the default) or minimal (one line)
```

A wrong value stops glisr with an error. The error names the key and the allowed values.

## Development

```sh
brew install cargo-nextest cargo-deny taplo typos-cli cargo-shear
just          # format check, clippy, tests, rustdoc, cargo deny and audit
just run      # build and start glisr
just --list   # all recipes
```

`AGENTS.md` has the code layout, the rules and the workflow for contributors.

## AI assistance

The maintainer writes glisr with the help of Claude by Anthropic. The maintainer reviews and
tests each change.

## License

glisr has the MIT license. See `LICENSE`.
