# Bracketlint development commands. Run `just` to list them.
#
# The everyday ones are here. The rest are in modules, next to what they work
# on: `just docs` lists those for the docs, for example.

set positional-arguments

# The real-world templates: `just corpus` prints how they do
mod corpus 'tests/corpus'

# The user guide and the API docs
mod docs

# The npm packages
mod npm

# The Python in tests/engines
mod python 'tests/engines'

# Releases: `just release` tags one
mod release

# List available recipes
default:
    @just --list --unsorted

# Install the pinned toolchain and the pre-commit hooks
setup:
    rustup toolchain install
    @command -v pre-commit >/dev/null || { echo "pre-commit not found, install it with 'brew install pre-commit' or 'pipx install pre-commit'"; exit 1; }
    pre-commit install

# Install the `bracketlint` binary from this checkout into ~/.cargo/bin
install:
    cargo install --locked --path crates/bl

# Remove the installed `bracketlint` binary
uninstall:
    cargo uninstall bracketlint

# Build the workspace
build:
    cargo build --workspace

# Build an optimised `bracketlint` binary into target/release
build-release:
    cargo build --release -p bracketlint

# Run the CLI from source in the current directory, e.g. `just run check templates/`
[no-cd]
run *args:
    cargo run -q -p bracketlint -- "$@"

# Run all tests, extra args go to `cargo test`, e.g. `just test -p bl_parse`
test *args:
    cargo test "$@"

# Run only the UI snapshot tests in tests/cases and the corpus in tests/corpus, optionally filtered by name
test-ui *filter:
    cargo test -p bl_tests -- "$@"

# Re-generate the `.stderr`/`.stdout` snapshots in tests/cases, and the baselines in tests/corpus, from current output
update-snapshots *filter:
    REGENERATE_OUTPUT=true cargo test -p bl_tests -- --skip ensure_regenerate_output_is_disabled "$@"

# Run the lexer, parser and formatter benchmarks, extra args go to divan, e.g. `just bench django`
bench *args:
    cargo bench -p bl_benchmark -- "$@"

# Run clippy, denying warnings
clippy:
    cargo clippy --workspace --all-targets -- -D warnings

# Format all code
fmt: python::fmt
    cargo fmt --all

# Check the formatting of the Rust without changing files
fmt-check:
    cargo fmt --all -- --check

# Run clippy, the formatting check, and ruff and ty on the Python
lint: clippy fmt-check python::lint

# Run everything CI runs: tests, clippy, ruff, ty and the formatting checks
ci: test lint

# Remove build artifacts
clean:
    cargo clean
    rm -rf docs/book
