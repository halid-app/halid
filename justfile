# Halid's everyday commands. `just` lists them; docs/building.md and
# CONTRIBUTING.md say what each runs and why. The UI's own work is in the npm
# scripts in ui/, which these call.

set positional-arguments

# Where the app keeps its library, config, cache and log when it runs from
# here: a scratch directory under target/, never the user's own (AGENTS.md,
# "Traps"). `HALID_DIR=<dir> just …` picks another, and `HALID_DIR= just …`
# the user's own.
halid_dir := env('HALID_DIR', justfile_directory() / 'target' / 'scratch')

[private]
default:
    @just --list --unsorted

# What a new clone needs: the git hooks, the WebAssembly target and the UI's packages
[group('setup')]
setup:
    sh .githooks/install
    rustup target add wasm32-unknown-unknown
    cd ui && npm ci

# The app in a window, with hot reload, on the scratch library
[group('app')]
[working-directory('ui')]
dev *args:
    HALID_DIR={{ quote(halid_dir) }} npm run app:dev -- "$@"

# A release build and its installers, in target/release/bundle/ (`--bundles app`: the app alone)
[group('app')]
[working-directory('ui')]
app *args:
    npm run app:build -- "$@"

# Opens the release build on the scratch library
[group('app')]
[macos]
run:
    HALID_DIR={{ quote(halid_dir) }} open -n target/release/bundle/macos/Halid.app

# Opens the release build on the scratch library
[group('app')]
[linux]
[windows]
run:
    HALID_DIR={{ quote(halid_dir) }} target/release/halid-app

# The UI in a browser, on the mock backend
[group('app')]
[working-directory('ui')]
web port='5173':
    npm run dev -- --port {{ port }}

# The command line tool, e.g. `just cli convert <roll> --film c41`; paths are from where you are
[group('app')]
[no-cd]
cli *args:
    @cargo run --release --quiet -p halid-cli -- "$@"

# What to run before pushing: CI's checks but the dependencies and the end-to-end tests
[group('check')]
check: clippy test contract check-ui

# Clippy, with warnings as errors
[group('check')]
clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# The Rust tests; arguments go to cargo test, e.g. `just test levels`
[group('check')]
test *args:
    cargo test --workspace --locked "$@"

# The UI's types match the Rust they're generated from (contract.gen.ts)
[group('check')]
contract:
    cargo test -p halid-state --features ts --test contract --locked

# Generates the UI's types from the Rust again, after a change to a type or its doc comment
[group('check')]
contract-update:
    FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract

# The UI's checks: tokens, format, types, lint, unit tests and unused code
[group('check')]
[working-directory('ui')]
check-ui:
    npm run wasm
    npm run check
    npm run knip

# Formats the UI's code with Prettier
[group('check')]
[working-directory('ui')]
format:
    npm run format

# The UI's keyboard tests in Chrome, on the mock backend; they use a Vite server already on 5173, whichever checkout it serves
[group('check')]
[working-directory('ui')]
e2e *args:
    npm run e2e -- "$@"

# The real app's tests (SPEC §12), with the CLI and the app's test build made first
[group('check')]
e2e-app:
    cargo build --release -p halid-cli
    cd ui && npm run app:build:e2e && npm run e2e:app

# The golden images (tests/golden/README.md)
[group('check')]
golden:
    cargo run --release -p halid-cli -- golden check

# The dependencies' licences, advisories and sources (deny.toml)
[group('check')]
deny:
    cargo deny check
