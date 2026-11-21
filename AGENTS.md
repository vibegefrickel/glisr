# AGENTS.md

This file is the entry point for each person and coding agent that works on glisr. Read it
first. Then read `docs/PLAN.md` for the design and the open work.

## What this is

glisr is lighterpack in the terminal, written in Rust. It holds a gear closet and packing lists
for hiking and bikepacking. It shows the items of a list by category, the weight totals and a bar
chart per category.

- The data lives in one SQLite file, `~/.local/share/glisr/glisr.sqlite3`. It is the only copy.
- glisr imports and exports the CSV format of lighterpack.
- glisr uses grams only and English texts only.
- glisr needs no network, no API key and no login.
- The target is macOS on Apple Silicon, in Ghostty. The flag glyphs are Nerd Font symbols.
- The maintainer is the only user today. Write user-facing texts for other people anyway.
- glisr has no release. A user clones the repository and runs `just install`.

The stack is ratatui 0.30, crossterm 0.29, rusqlite with the bundled SQLite, clap, serde, toml,
jiff and tracing. The shared screen frame comes from the library crate `tuilibr`, a path
dependency on the sibling checkout `../tuilibr`, without its default feature `pictures`. glisr
has no tokio and no background task.

cargo denies a dependency that no target uses. A change that needs a new crate adds it to
`Cargo.toml` with a one-line comment.

## Build, test, run

```sh
just                 # = just check: fmt --check, clippy with denied warnings, nextest, rustdoc, cargo deny, audit
just fix             # clippy --fix + cargo fmt
just test [FILTER]   # cargo nextest (falls back to cargo test)
just coverage        # line coverage summary (cargo-llvm-cov)
just build | run | install | uninstall
just fmt | lint | doc | deny | outdated   # the single steps
just audit           # TOML and justfile format, spelling, unused dev-dependencies (taplo, typos, cargo-shear)
```

Plain cargo works too. Homebrew's rustup is keg-only. Before you run cargo, run
`export PATH="/opt/homebrew/opt/rustup/bin:$PATH"`. The justfile does this itself.

The repository sets the toolchain channel, the formatter and the lints:

- `rust-toolchain.toml`: the current stable with rustfmt, clippy and rust-analyzer.
- `rustfmt.toml`: the 2024 style edition. Format on save.
- `Cargo.toml` `[lints]` and `clippy.toml`: the lint table and its thresholds.
- `deny.toml`: only permissive licenses, and only crates from crates.io.

glisr writes its log to `~/.local/state/glisr/glisr.log`. At 10 MiB, the log moves to
`glisr.log.1`. `GLISR_LOG=debug glisr` raises the level. `GLISR_HOME=/tmp/x glisr` moves the
config, data and state directories below one root.

## Rules

### Code style

- **Functions stay small.** The clippy thresholds are 150 lines and a cognitive complexity of
  25, as in the shared crate. Functions take fewer than 7 arguments. A dispatcher is a thin
  `match` over methods.
- **Pure code motion stays pure.** A refactor does not change behavior. Features come
  separately.
- **Idiomatic, short Rust.** Use `let else`, `is_some_and`, iterators and small functions. Give
  each function a one-line doc comment that says why, not what.
- **Lints are configuration, not attributes.** The lint set is in `Cargo.toml`. A local
  exception is `#[expect(lint, reason = "...")]`, never a bare `#[allow]`.
- **No `unwrap` or `expect` outside tests.** clippy enforces this.
- **No `unsafe`.** `Cargo.toml` denies it.
- **Every item is `pub(crate)`, never `pub`.** glisr is a binary crate. `unreachable_pub` fails
  on a bare `pub`.
- **One formatter, one style.** rustfmt with `rustfmt.toml`. The hook runs `cargo fmt --check`.
- **No abbreviations** in names. Write `category`, not `cat`.
- **Language:** code, comments and docs are in English. Docs follow ASD-STE100 Simplified
  Technical English.
- **Every edit goes through `Store`.** The TUI reads the `Library` in memory. A key builds an
  `Edit`. The session writes it through a `Store` method, one SQLite transaction each, then loads
  the `Library` again. `App` has no disk access. No other module opens the database.
- **Shared types live in `src/model.rs`.** A module adds no second `Item` or `List` type.
- **A pure module without a caller** has `#![cfg_attr(not(test), expect(dead_code, reason =
  "..."))]` at the top of its module root. The reason names the milestone that adds the caller.

### Tests

- Unit tests sit next to the code in a `tests` module. A large `tests` module goes into its own
  file `tests.rs` (`#[cfg(test)] mod tests;`), and the module becomes a directory: `name/mod.rs`
  holds the code and `name/tests.rs` the tests. clippy (`self_named_module_files`) rejects a
  `name.rs` next to a `name/` directory. If the tests grow past about 300 lines, split them into
  a `tests/` directory: `mod.rs` holds the shared helpers, and each topic gets one file. Fixture
  files sit in a `fixtures/` directory of the module.
- A test writes files only below a `tempfile::tempdir()`. A test opens the store below that
  directory, never the database of the maintainer.
- The gear in tests, fixtures and docs is invented. The exports of the maintainer in `lists/`
  are not fixtures and stay out of git.
- **Read the coverage before and after a change** (`just coverage`). New code needs tests. A
  pure module (`model`, `totals`, `store`, `import`, `chart`, `config`) reaches 90 % line
  coverage or more. The report of a worker gives the line coverage of each file that it changed.

## Layout

```
src/main.rs        clap: `glisr` (the TUI), `glisr import`, `glisr export`, `glisr list`,
                   `glisr paths`, logging
src/paths.rs       the file names on the XDG directories of `tuilibr::dirs::AppDirs`
src/model.rs       the ids, Grams, Library, Item, ClosetCategory, List, Link, Category, Row,
                   Flags, Measure, Totals, and the edit targets RowPlace, ClosetPlace, ItemDraft
src/totals.rs      the weight totals of a list and of a category, pure
src/store/         the SQLite store: open and migration (mod.rs, schema.rs), the load into a
                   Library (load.rs), the edits (items.rs, lists.rs, links.rs, rows.rs), the
                   edits with a new category or closet category in one transaction (drafts.rs),
                   the dense positions (positions.rs), the import transaction (import.rs), tests/
src/import/        `glisr import` (mod.rs), the CSV parse and the units (csv.rs), `glisr export`
                   and `glisr export --all` (export.rs), fixtures/example.csv, tests/
src/config.rs      config.toml: Config with a frame::Layout, the defaults for a missing file
src/chart/         bars.rs: the horizontal bars as strings, pure and without ratatui
src/tui/           mod.rs (the terminal setup, the pausable reader thread), session/ (the
                   loop over the mpsc channel, edit.rs writes an Edit through the store,
                   editor.rs lends the terminal to the editor of Ctrl-G), app/ (the
                   state: the entries, the content lines, the navigation, the filter, the
                   status, dialog.rs, editor.rs (the text of Ctrl-G), picker.rs, form.rs,
                   order.rs (the `o` order of the rows), edit/
                   with the Edit type and the edit keys per view, links.rs for the details),
                   draw/ (entries, closet, lists, list, details (the chart, the note and
                   the links), chart, body, form, picker, status, pictures), colors (the category
                   colours), mouse/, keys, format, help
docs/PLAN.md       the design, the milestones and the decisions
lists/             the lighterpack exports of the maintainer, ignored by git
../tuilibr/        the shared screen frame, a sibling crate (path dependency)
```

`docs/PLAN.md`, "Code layout", lists the modules of the later milestones. A milestone that adds a
module adds its line here.

## Gotchas

- cargo denies a dependency that no target uses (`[lints.cargo] unused_dependencies`). It never
  checks `[dev-dependencies]`. `just audit` runs cargo-shear for those and for empty files.
- The TUI owns stdout. Never print in the TUI code. Use `tracing`. The commands `glisr list`,
  `glisr import` and `glisr export` write to the `Write` that `run` takes from stdout, so the
  tests read their output. Only `glisr paths` prints, with
  `#[expect(clippy::print_stdout, reason = "...")]`.
- rusqlite 0.38 and newer read no `u64`. Read `COUNT(*)` as `i64` and convert it.
- The frame, the terminal session, the text field, the time texts, the XDG directories, the
  atomic write, the capped log and the casts of a float to an integer (`tuilibr::cells`) are
  the crate `tuilibr`.
  Do not edit `../tuilibr` from glisr, and do not copy its code into glisr. Send a change of a
  shared part as a request to the session that owns `../tuilibr`. That session runs
  `just check` there, then `just check` here. The maintainer commits the crate before the app.
- glisr is an app of tuilibr: `just apps-check` in `../tuilibr` runs `just check` here, and
  `just lints-diff` compares the lint tables. An intended lint difference gets one line with its
  reason in `[app.glisr]` of `tuilibr/lints-allow.toml`.
- `frame::accent()` is the one colour of everything active. A highlight of the active state goes
  through `frame::selection()`, `unfocused_selection()`, `pill()`, `selected_pill()` or
  `accent()`, never through an own colour literal. The category colours are the one exception:
  `tui::colors` gives each category of a list one of ten RGB colours with distinct hues. The
  ANSI palette has too many blue tones for a chart. The heading block and the chart bar of a
  category take that colour. The list kinds keep ANSI colours. The closet and lists table headings take `DarkGray` with `White`.
- Each Nerd Font glyph takes a slot of 2 cells, because `unicode-width` gives 1 for the Private
  Use Area and many terminals draw the glyph wider. No text starts in the cell after a glyph.

## Workflow for agents

- Read `docs/PLAN.md` before a change. When a milestone closes, update `docs/PLAN.md`.
- Run `just check` before you report. The shared pre-commit hook of the dotfiles
  (`core.hooksPath`) runs `just check` on every commit. `SKIP_CHECK=1 git commit` or
  `git commit -n` skips it once.
- Workers of the herdr-worktrees skill follow `.claude/worker-rules.md`. They run no git and
  change only the files of their scope. Worker briefs go to `/tmp/glisr-brief-<topic>.md`.
- The maintainer does all git work. Report the changed files and a Conventional Commits
  message (`type(scope): description`).
