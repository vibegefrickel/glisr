- Never run a git command in this repository. This rule includes `git rm --cached`, `git restore`
  and the read-only commands `git status`, `git diff` and `git log`. Read files to see changes.
  Delete files with `rm`.
  The maintainer does all git work.
- Follow AGENTS.md. Run `just check` before you report. Use no abbreviations. Keep pure code
  motion pure.
- Do not edit `docs/PLAN.md`, `AGENTS.md` or `README.md`. Put notes for them in your report.
- Change only the files of your scope. `Cargo.toml`, `Cargo.lock`, `src/main.rs`,
  `src/model.rs`, `src/config.rs` and `src/paths.rs` are shared. If your scope does not name one
  of them and your module needs a change there, write the exact change into your report. The
  orchestrator applies it.
- A test writes files only below a `tempfile::tempdir()`. A test opens the SQLite store below
  that directory, never the database of the maintainer. The gear in a test or a fixture is
  invented. The exports in `lists/` are not fixtures.
- If a pure module has no caller yet, put
  `#![cfg_attr(not(test), expect(dead_code, reason = "..."))]` at the top of its module root.
  The reason names the milestone that adds the caller.
- Run `just coverage` before you report. Give the line coverage of each file that you changed.
  A pure module needs 90 % or more. If a line cannot have a test, name it and give the reason.
- Keep the style of the sibling projects wettr, youtr, agendr and tuilibr in
  `/Users/webgefrickel/Projects/dev/`: the same formatting, lints, checks and test layout.
- Do not edit `../tuilibr`. A change of a shared part goes as a note in your report. The
  orchestrator sends it to the session that owns the crate.
- The crate `../tuilibr` resolves in a worktree through the symlink
  `~/.herdr/worktrees/glisr/tuilibr`. The orchestrator keeps it. If cargo cannot find the crate,
  write that into your report and stop. Do not create, edit or remove a symlink. A plain
  `ln -s` on an existing link writes a second link into `~/Projects/dev/tuilibr`.
