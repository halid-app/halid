# Halid's commands for building, running, checking and measuring it: `just`
# lists them. This is the one list: the docs name these recipes rather than
# copy the commands. The UI's own work is in the package scripts in ui/, which
# these call. A path given to a recipe is taken from where you run it.

set positional-arguments

# Where the app keeps its library, config, cache and log when it runs from
# here: a scratch directory under target/, never the user's own (AGENTS.md,
# "Traps"). `HALID_DIR=<dir> just …` picks another, and `HALID_DIR= just …`
# the user's own.
halid_dir := env('HALID_DIR', justfile_directory() / 'target' / 'scratch')

[private]
default:
    @just --list --unsorted

# What a clone needs, and again when .githooks/ changes: the git hooks, the WebAssembly target, the tests' runner (cargo-nextest), the UI's packages and Playwright's WebKit
[group('setup')]
setup:
    sh .githooks/install
    rustup target add wasm32-unknown-unknown
    cargo install --locked cargo-nextest
    cd ui && pnpm install --frozen-lockfile && pnpm exec playwright install webkit

# For development: pulls main, then what `just setup` sets up, as it may have changed; nothing installed in Applications
[group('setup')]
sync: pull-main
    just setup

# The developer tool (golden images, detection checks, synthetic rolls), in target/release/halid
[group('app')]
build-cli:
    cargo build --release -p halid-cli

# The app in a window, with hot reload, on the scratch library
[group('app')]
[working-directory('ui')]
dev *args:
    HALID_DIR={{ quote(halid_dir) }} pnpm run app:dev "$@"

# A release build and its installers, in target/release/bundle/ (`--bundles app`: the app alone)
[group('app')]
[working-directory('ui')]
app *args:
    pnpm run app:build "$@"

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

# Builds the app and installs it in /Applications as install.sh installs a release: Halid asked to quit first, the signature checked (HALID_INSTALL_DIR for another folder)
[group('app')]
[macos]
install: (app "--bundles" "app")
    bash install.sh --from target/release/bundle/macos/Halid.app

# Builds the installer and runs it, once Halid has quit as its ✕ quits it
[group('app')]
[windows]
install: (app "--bundles" "nsis")
    node ui/scripts/install-build.mjs

# Builds the AppImage and puts it in ~/Applications as Halid.AppImage (HALID_INSTALL_DIR for another folder)
[group('app')]
[linux]
install: (app "--bundles" "appimage")
    node ui/scripts/install-build.mjs

# The newest Halid on this computer: pulls main, then installs it (`just install`)
[group('app')]
update: pull-main
    just install

# Main, fast-forward only: it stops on another branch, or a main with commits of its own
[private]
pull-main:
    test "$(git branch --show-current)" = main || { echo "this pulls main: switch to it first (git switch main)" >&2; exit 1; }
    git pull --ff-only origin main

# The UI in a browser, on the mock backend, on HALID_UI_PORT or the port given (5173 by default)
[group('app')]
[working-directory('ui')]
web port=env('HALID_UI_PORT', '5173'):
    HALID_UI_PORT={{ port }} pnpm run dev

# The developer tool, e.g. `just cli golden synth --out <dir>`
[group('app')]
[no-cd]
cli *args:
    @cargo run --release --quiet -p halid-cli -- "$@"

# Before pushing: the spec's issue links, the Rust's format, clippy, the Rust tests, the contract and the UI's checks, all as CI runs them
[group('check')]
check: spec fmt clippy test contract check-ui

# SPEC.md links an issue only for what isn't built yet, and in full (AGENTS.md, "The spec follows the code")
[group('check')]
spec:
    @if grep -nE '(^|[^[])#[0-9]{1,5}([^0-9A-Za-z_-]|$)' SPEC.md; then echo "SPEC.md: an issue number that isn't a full link. What's built carries none; what isn't links its issue in full (AGENTS.md, \"The spec follows the code\")." >&2; exit 1; fi

# The Rust is formatted as rustfmt formats it (rustfmt.toml); `just format` formats it
[group('check')]
fmt:
    cargo fmt --all --check

# Clippy, with warnings as errors
[group('check')]
clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings

# The Rust tests: unit, synthetic, engine and golden, through cargo-nextest; arguments go to it, e.g. `just test levels`
[group('check')]
test *args:
    cargo nextest run --workspace --locked "$@"
    cargo test --workspace --doc --locked

# The UI's types match the Rust they're generated from (contract.gen.ts), which --workspace doesn't test
[group('check')]
contract:
    cargo test -p halid-state --features ts --test contract --locked

# Generates the UI's types from the Rust again, after a change to a type or its doc comment
[group('check')]
contract-update:
    FC_UPDATE_CONTRACT=1 cargo test -p halid-state --features ts --test contract

# Generates the UI's tokens.css and DESIGN.md again, after a change to its design tokens (ui/src/styles) or SPEC §10's visual direction
[group('check')]
[working-directory('ui')]
tokens:
    pnpm run tokens

# The UI's checks: tokens, format, types, lint, unit tests, and files, exports and dependencies nothing uses
[group('check')]
[working-directory('ui')]
check-ui:
    pnpm run wasm
    pnpm run check
    pnpm run knip

# Formats the Rust with rustfmt and the UI's code with Prettier
[group('check')]
format:
    cargo fmt --all
    pnpm --dir ui run format

# The UI's keyboard tests in Chrome and WebKit, on the mock backend, on a dev server of their own on HALID_UI_PORT (AGENTS.md, "Ports")
[group('check')]
[working-directory('ui')]
e2e *args:
    pnpm run e2e "$@"

# The real app's tests (SPEC §12), on a test build of the app, its WebDriver on TAURI_WEBDRIVER_PORT (AGENTS.md, "Ports")
[group('check')]
e2e-app: build-cli
    cd ui && pnpm run app:build:e2e && pnpm run e2e:app

# The updater end to end on macOS (NFR-DIST-02): an older test build updated to this one, with throwaway keys
[group('check')]
[macos]
e2e-app-update:
    cd ui && pnpm run app:build:update && pnpm run e2e:app:update

# The golden images (tests/golden/README.md): the synthetic cases, or e.g. `--manifest tests/golden/manifest.toml`
[group('check')]
[no-cd]
golden *args:
    cargo run --release -p halid-cli -- golden check "$@"

# Decodes every RAW file in a folder through halid-raw (docs/raw-coverage.md)
[group('check')]
raw-samples folder:
    FC_RAW_SAMPLES={{ quote(join(invocation_directory(), folder)) }} cargo test --release -p halid-raw --test decode real_samples -- --nocapture

# A new dependency: its licence, advisories and source (deny.toml), with every feature, as CI checks them
[group('check')]
deny:
    cargo deny --all-features check

# The benchmarks: the pipeline's stages, a keypress's tile and detail, an import and an export, on a synthetic frame or the RAW named
[group('measure')]
[script('sh')]
bench raw='':
    set -eu
    if [ -n "$1" ]; then export FC_BENCH_RAW={{ quote(join(invocation_directory(), raw)) }}; fi
    cargo bench -p halid-core --bench pipeline
    cargo bench -p halid-engine --bench preview
    cargo bench -p halid-cli --bench export

# Frame detection against corners a person checked (tests/golden/README.md): the synthetic captures, or e.g. `--manifest <file> --sheet <dir>`
[group('measure')]
[no-cd]
golden-detect *args:
    cargo run --release -p halid-cli -- golden detect "$@"

# M1's targets (SPEC §11) on a roll of copies of one RAW, 36 unless frames says otherwise, 3 or more (docs/performance.md)
[group('measure')]
perf raw frames='36':
    cargo run --release -p halid-engine --example perf -- {{ quote(join(invocation_directory(), raw)) }} {{ quote(frames) }}
