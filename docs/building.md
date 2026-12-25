# Building Halid

How to build the app and the `halid` command line tool from source, and run the tests. [CONTRIBUTING.md](../CONTRIBUTING.md) says how changes are made; [SPEC.md](../SPEC.md) is the product and technical spec.

## Build

Requires Rust 1.90 or newer installed with [rustup](https://rustup.rs), a C
compiler, and [just](https://just.systems) 1.44 or newer (`brew install just`
or `cargo install just`; Linux distributions' packages are often older).
`lcms2` builds its vendored Little CMS into the app, so a system copy isn't
needed, nor used.

The desktop app also needs Node 26 (`ui/.nvmrc`), [pnpm](https://pnpm.io),
and the system webview's development files: none on macOS and Windows, and
WebKitGTK on Linux. In a browser the UI runs on a mock backend, the core
compiled to WebAssembly, so Rust also needs that target, which `just setup`
adds with rustup.

Install pnpm with `npm install -g pnpm`, on macOS, Windows and Linux alike:
Node 26 no longer comes with Corepack. Whichever version that gives, pnpm
runs the one `ui/package.json` pins (`packageManager`), and fetches it the
first time. It refuses any Node but 26, and before each of the UI's scripts
it installs the packages again when they don't match the lockfile, so a pull
that changed them needs no step of its own.

pnpm runs a package's build script only when `ui/pnpm-workspace.yaml`'s
`allowBuilds` allows it. None does now: every package the UI uses works
without its script. A new package with a script stops the install until it's
listed there, allowed or not: the maintainer's call (`pnpm approve-builds`),
like the package itself.

### Windows

- **The C compiler** is Visual Studio's or its Build Tools', with the *Desktop
  development with C++* workload.
- **Rust** must come from rustup, not the standalone installer, which can't
  add the WebAssembly target.
- **Run `just` from Git Bash,** which comes with
  [Git for Windows](https://git-scm.com/download/win). The recipes need `sh`,
  which PowerShell often can't find.
- **A clone made before the repository forced LF** still has CRLF files, and
  `just check` fails on them. With no uncommitted work, run this once:
  `git rm --cached -r . && git reset --hard`.

### Linux

On Debian and Ubuntu, install
`libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`. Other
distributions need the same libraries under their own names. CI runs on Ubuntu
only.

### Nix

`nix build` builds the app as the flake installs it (`flake.nix`,
`nix/package.nix`, SPEC NFR-DIST-04), into `result/`. Cargo's packages come
from `Cargo.lock`, but the UI's are fetched once as a whole and checked
against `pnpmDeps.hash` in `nix/package.nix`. A change to
`ui/pnpm-lock.yaml` changes that hash, and CI's Nix job fails until it's
updated: set it to `""`, run `nix build`, and put the hash it reports in
its place. `nix flake update` moves the pinned
nixpkgs (`flake.lock`).

### Commands

The commands are in the [justfile](../justfile), and `just` lists them. To
start:

```sh
just setup       # once per clone: the git hooks, the WebAssembly target, the tests' runner, the UI's packages
just sync        # pulls main, then runs just setup again: for development, after others' changes
just build-cli   # the developer tool (golden images, detection checks, synthetic rolls), in target/release/halid
just dev         # the app in a native window, with hot reload
just app         # a release build and installers in target/release/bundle/
just install     # a release build, installed: in /Applications (macOS), by its installer (Windows), in ~/Applications (Linux)
just update      # pulls main and installs it: the newest Halid on this computer
just run         # opens that release build
```

The app keeps its library in the user's data directory. `just dev` and
`just run` keep it in `target/scratch` instead, so trying a build never
touches your own. `HALID_DIR=<dir>` picks another directory, and
`HALID_DIR=`, set to nothing, your own library.

Halid opens none of the webview's own right-click menu outside text fields
(SPEC NFR-PLAT-02). In `just dev` and the browser's dev server, a right-click
with Alt (Option) held opens it, for Inspect Element.

## The workspace

| Crate | What it does |
|---|---|
| `crates/halid-core` | The pipeline (§8 stages 2–10), film base sampling, auto levels, Lab steps, LUT baking, and the §9.6 data model. Pure computation: no I/O, no UI. |
| `crates/halid-raw` | RAW decoding with [rawler](https://crates.io/crates/rawler) to linear camera RGB (stage 1): superpixel proxies (2×2 Bayer, 3×3 X-Trans), PPG / Markesteijn demosaic at full resolution, the RAW's embedded preview, and its camera and capture time read without decoding. |
| `crates/halid-io` | 16-bit TIFF and 8-bit JPEG writers with embedded ICC profiles (Little CMS); the scan, variant and library files (§9.6) with schema migrations; the half-float proxy files. |
| `crates/halid-state` | The app's rules as a pure state machine: library operations, Lab-mode actions, per-frame undo, the library query. Commands in; events and side effects out (§9.3). |
| `crates/halid-engine` | The app's backend: `halid-state` on its own thread against real files, with autosave (500 ms after the last change, and on close and quit), and import: a folder summed up (frame order, camera, capture window, a flat-field candidate), flat-fields checked, and its frames read with progress. Previews (§9.4): the proxy and thumbnail cache, analysis, and render workers that coalesce to each frame's latest revision. |
| `crates/halid-wasm` | `halid-state` compiled to WebAssembly, for the UI's mock backend. |
| `crates/halid-cli` | The project's developer tooling, never shipped to users: the `halid` binary, with the golden-image harness and the frame detection checks ([tests/golden/README.md](../tests/golden/README.md)), the synthetic rolls and libraries the tests are made from (`halid golden synth`, `halid golden library`), and the export benchmark. `halid --help` lists its commands. |
| `app` | The desktop app: a Tauri 2 shell around the React UI in `ui/` (see [ui/README.md](../ui/README.md)). It runs the UI on `halid-engine`, and serves its previews to the webview through the `fc://` scheme (§9.4). |

## Tests and benchmarks

`just` lists the checks and tests under *check*, and the benchmarks under
*measure*. `just test` runs the Rust tests through
[cargo-nextest](https://nexte.st), as CI does: each test in a process of its
own, all of them across every core. `cargo test --workspace` runs the same
tests, more slowly.

A few need more than the code:

- `just raw-samples <folder>` decodes every RAW file in a folder, such as
  the samples in [raw-coverage.md](raw-coverage.md).
- `just bench <RAW>` and `just perf <RAW>` measure on a real RAW file, best
  a 24 MP one. Without one, `just bench` uses a synthetic frame.
- `just e2e` runs the UI's keyboard tests in Chrome and in Playwright's
  WebKit (`just setup` installs it), and `just e2e-app` the real app's
  (SPEC §12), on a test build it makes first. On macOS, `just e2e-app-update`
  installs an update end to end ("Releases and updates", below). `just e2e`
  starts a dev server of its own on `HALID_UI_PORT` (5173 by default), so it
  stops when another server holds the port: pick another one
  (`HALID_UI_PORT=5180 just e2e`), or name the port of a `just web` you
  started in the same checkout to reuse it. `just e2e-app` drives the app
  through WebDriver on `TAURI_WEBDRIVER_PORT` (4445 by default), and would
  drive whichever app answers there. So it stops when the port is taken,
  and names the process holding it, often another checkout's test app:
  quit that, or pick another port (`TAURI_WEBDRIVER_PORT=4480 just e2e-app`).
- `just golden-detect` checks frame detection on the synthetic captures, and
  with `--manifest` on your own rolls, against crops you checked
  ([tests/golden/README.md](../tests/golden/README.md#frame-detection)).

[performance.md](performance.md) has M1's measurements against SPEC §11.

## Releases and updates

Releases are made with [Knope](https://knope.tech) (`knope.toml`):

1. **Each pull request** that changes something users notice adds a change file (CONTRIBUTING.md, "The changelog").
2. **On every merge to `main`,** `.github/workflows/prepare-release.yml` runs `knope prepare-release`. It opens, or
   updates, the release pull request *chore(release): prepare &lt;version&gt;* from the `release` branch. The version is
   raised in `Cargo.toml`, `Cargo.lock` and `ui/package.json`, the version's section is added to
   `CHANGELOG.md`, and the change files are deleted. With no change files there's nothing to release.
3. **Merging the release pull request** runs `.github/workflows/release.yml`. It builds, signs and checks the bundles for
   the three systems, tags `v<version>`, and publishes the GitHub release, with that section as its notes, as the
   latest release (while the repository is private, it's an internal draft instead). The updater's
   manifest carries the latest ten releases' notes, which the app narrows to the ones after the version it runs; the
   bundles carry `CHANGELOG.md` for the app's *What's new*.

**The first release is 0.1.0,** the first public beta: the version the files carry, which `prepare-release.yml` keeps
until a `v*` tag exists. After it, Knope picks the version from the change files: before 1.0, something new (`minor`)
raises the last number, and a breaking change (`major`) the middle one. To choose one yourself, run
`knope prepare-release --override-version <version>` on a branch with a GitHub token. `gh workflow run release.yml`
builds a `build-<run>` draft by hand, for testing.

Knope pushes and opens the release pull request with the token of a GitHub App, so CI runs on it as on any other.
GitHub's own Actions token would do, but GitHub holds the checks on a pull request that token pushed until someone with
write access chooses *Approve workflows to run*. To set the app up, once:

1. In the organisation's *Settings → Developer settings → GitHub Apps → New GitHub App*: any name and homepage URL,
   *Webhook* not active, and as repository permissions only *Contents* and *Pull requests*, both *Read and write*.
   Only on this account.
2. *Install App*, on the halid repository only.
3. In the app's settings, *Generate a private key*.
4. In the repository's *Settings → Secrets and variables → Actions*: the app's client ID as the variable
   `RELEASE_APP_CLIENT_ID`, and the whole downloaded `.pem` file as the secret `RELEASE_APP_PRIVATE_KEY`.

Without them, `prepare-release.yml` uses GitHub's own token, which needs *Settings → Actions → General → Workflow
permissions → Allow GitHub Actions to create and approve pull requests*, and the release pull request waits for that
approval.

### Signing on macOS

macOS builds are signed with Halid's own self-signed certificate, "Halid Signing", the same for every release
(NFR-DIST-01). There's no Apple Developer account, so the app isn't notarized. A signature that stays the same lets
macOS keep what it allowed Halid (the Documents folder, a drive) across updates; an ad-hoc signature changes with
every build. `install.sh` installs only an app signed with it. To set it up, once, on the Mac you keep the key on:

```sh
cd ui
pnpm run signing:identity                           # makes ~/.halid-signing: the key, its certificate and a keychain
pnpm --silent run signing:identity --requirement    # the line to pin in install.sh
```

1. Put that line in `install.sh` as `REQUIREMENT`, in a pull request. From then on `pnpm run app:build` refuses to
   sign a build that doesn't meet it.
2. Add the certificate and its password as the repository's Actions secrets:
   ```sh
   base64 -i ~/.halid-signing/halid-signing.p12 | gh secret set MACOS_SIGNING_P12 -R halid-app/halid
   gh secret set MACOS_SIGNING_P12_PASSWORD -R halid-app/halid < ~/.halid-signing/p12.password
   ```
3. Back up `~/.halid-signing`. A new certificate is a new signature: every Mac would ask again for what it allowed, and
   `install.sh` would refuse the new builds until it's pinned.

`pnpm run app:build` signs with the certificate when `~/.halid-signing` has it (`HALID_SIGNING_DIR` points elsewhere),
and ad hoc when it doesn't. Its keychain is never left on the keychain search list. The release workflow imports the
secrets and sets `HALID_SIGN=required`, so a release is never signed ad hoc once they're there.

The app can update itself (NFR-DIST-02). Tauri signs each update with the project's private key, and the app checks
the signature against the public key in `app/tauri.conf.json` (`plugins.updater.pubkey`, minisign key
`73F12CC38FE9B0A4`). It was set up once, like this:

```sh
pnpm --dir ui exec tauri signer generate -w ~/.tauri/halid.key   # asks for a password; prints the public key
```

1. Put the public key in `app/tauri.conf.json` as `plugins.updater.pubkey`, in a pull request.
2. Add the private key's contents and its password as the repository's Actions secrets `TAURI_SIGNING_PRIVATE_KEY`
   and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Keep the key file somewhere safe: an update the app can install can only
   be signed with it.

With the secret set, `pnpm run app:build` adds `app/tauri.updater.conf.json`, so each bundle's update is signed, and the
release gets `latest.json` (`ui/scripts/update-manifest.mjs`). The app reads it from the latest published release.
Without the secret the bundles aren't signed as updates, and the release has no `latest.json`. A build from source has
the public key too, so it takes the official releases' updates when its user turns them on.

The app finds `latest.json` only once the repository is public and a release is published: `releases/latest` leaves
drafts out, and a private repository's files need a signed-in user. `release.yml` publishes the release pull request's
release once the repository is public; until then a check says it couldn't look.

`just e2e-app-update` checks an update end to end on macOS, as a release makes it, with two throwaway keys made and
deleted on the way, never the project's. It builds Halid 0.0.1 and this version as test builds; the old one looks for
updates on a local server. With *Check for updates* off it asks nothing. Help's *Check for updates…* finds the new
version, refuses its update signed with the other key and its bundle changed after it was signed, and installs it as
signed, starting again as the new version. It doesn't run on Windows or Linux yet.

