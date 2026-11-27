# The task runner. `just` runs `just check`, the gate of a commit. `just --list` lists the recipes.
# Homebrew's rustup is keg-only, so this file puts the toolchain shims on PATH.

set shell := ["zsh", "-euo", "pipefail", "-c"]
export PATH := "/opt/homebrew/opt/rustup/bin:" + env("PATH")

prefix := env("PREFIX", env("HOME") + "/.local")

# The build profile of the test runs. An app that tests in release sets `--release`. glisr has
# no picture decode, so it tests in the dev profile.
test_profile := ""

# Run `check`: formatting, lints, tests, docs and the dependency policy.
default: check

# Format the code in place.
fmt:
    cargo fmt

# Check the format and change no file.
fmt-check:
    cargo fmt --check

# `CARGO_BUILD_WARNINGS=deny` makes every warning an error. The variable changes no compiler
# flag, so rust-analyzer and the gate share their artifacts. Cargo.toml holds the lint table.
# Run clippy over all targets.
lint:
    CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets

# Apply the lint and formatting fixes that clippy and rustfmt can do on their own.
fix:
    cargo clippy --all-targets --fix --allow-dirty --allow-staged
    cargo fmt

# Without nextest, `cargo test` runs. The test builds deny warnings too. glisr is a binary
# crate, so it has no doc tests.
# Run the tests through nextest, one process per test.
test *ARGS:
    if command -v cargo-nextest >/dev/null; then CARGO_BUILD_WARNINGS=deny cargo nextest run {{ ARGS }}; else CARGO_BUILD_WARNINGS=deny cargo test {{ ARGS }}; fi

# Show the line coverage of each file with cargo-llvm-cov (`brew install cargo-llvm-cov`).
coverage:
    cargo llvm-cov --all-targets --summary-only

# Write the line coverage as HTML to target/llvm-cov/html and open it in the browser.
coverage-html:
    cargo llvm-cov --all-targets --html --open

# Run rustdoc over the crate. Each warning fails, for example a broken link or code block.
doc:
    RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items

# Run cargo deny over the licenses, advisories, duplicate versions and sources (deny.toml).
deny:
    cargo deny check

# List the updates that `cargo update` can take.
outdated:
    cargo update --dry-run --verbose 2>&1 | grep -E '^\s*(Updating|Unchanged)' || true

# Run the full gate of a commit.
check: fmt-check lint test doc deny audit

# The checks outside cargo, one text in every repository: the TOML format, the justfile format,
# the spelling, the unused dev-dependencies, the shell scripts when the repository has some, and
# every test with the orphan snapshots when the repository uses insta. The tools come from the
# Brewfile of the dotfiles: taplo, typos-cli, cargo-shear, shellcheck, shfmt, cargo-insta. Part of
# `check`, in place of `test` when the repository uses insta, so the suite runs once.
# Run the checks outside cargo: the formats, the spelling and the unused dev-dependencies.
audit:
    taplo fmt --check
    just --fmt --check --unstable
    typos
    cargo shear
    scripts=$(git ls-files '*.sh' | while read -r f; do if [ -f "$f" ]; then print -r -- "$f"; fi; done); if [ -n "$scripts" ]; then shellcheck -S warning ${=scripts}; shfmt -d -i 2 ${=scripts}; fi
    if grep -q '^insta' Cargo.toml; then CARGO_BUILD_WARNINGS=deny cargo insta test {{ test_profile }} --test-runner nextest --all-targets --unreferenced=reject; fi

# Build the release binary.
build:
    cargo build --release

# Build and start the TUI.
run *ARGS: build
    ./target/release/glisr {{ ARGS }}

# Install bin/glisr into the prefix (default ~/.local).
install: build
    install -d "{{ prefix }}/bin"
    install -m 755 target/release/glisr "{{ prefix }}/bin/glisr"

# Remove what `just install` put into the prefix.
uninstall:
    rm -f "{{ prefix }}/bin/glisr"

# Remove the build output.
clean:
    cargo clean
