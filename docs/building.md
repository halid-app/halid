# Building Halid

How to build the app and the `halid` command line tool from source, and run the tests. [CONTRIBUTING.md](../CONTRIBUTING.md) says how changes are made; [SPEC.md](../SPEC.md) is the product and technical spec.

## Build

Requires Rust 1.90 or newer and a C compiler. `lcms2` links a system
Little CMS through `pkg-config` when available, and otherwise builds its
vendored copy.

```sh
cargo build --release
```

The desktop app also needs Node 22 and the system webview's development
files: none on macOS and Windows, and WebKitGTK on Linux (on Debian and
Ubuntu, `libwebkit2gtk-4.1-dev libxdo-dev libssl-dev librsvg2-dev`). In a
browser the UI runs on a mock backend, the core compiled to WebAssembly, so
Rust also needs that target. Run it from `ui/`:

```sh
rustup target add wasm32-unknown-unknown
cd ui && npm ci
npm run app:dev     # the app in a native window, with hot reload
npm run app:build   # a release build and installers in target/release/bundle/
```

The app keeps its library in the user's data directory. To try it without
touching that, set `HALID_DIR` to another directory: the library and
config files go there instead.

## The workspace

| Crate | What it does |
|---|---|
| `crates/halid-core` | The pipeline (§8 stages 2–10), film base sampling, auto levels, Lab steps, LUT baking, and the §9.6 data model. Pure computation: no I/O, no UI. |
| `crates/halid-raw` | RAW decoding with [rawler](https://crates.io/crates/rawler) to linear camera RGB (stage 1): superpixel proxies (2×2 Bayer, 3×3 X-Trans), PPG / Markesteijn demosaic at full resolution, the RAW's embedded preview, and its camera and capture time read without decoding. |
| `crates/halid-io` | 16-bit TIFF and 8-bit JPEG writers with embedded ICC profiles (Little CMS); the scan, variant and library files (§9.6) with schema migrations; the half-float proxy files. |
| `crates/halid-state` | The app's rules as a pure state machine: library operations, Lab-mode actions, per-frame undo, the library query. Commands in; events and side effects out (§9.3). |
| `crates/halid-engine` | The app's backend: `halid-state` on its own thread against real files, with autosave (500 ms after the last change, and on close and quit), and import: a folder summed up (frame order, camera, capture window, a flat-field candidate), flat-fields checked, and its frames read with progress. Previews (§9.4): the proxy and thumbnail cache, analysis, and render workers that coalesce to each frame's latest revision. `halid convert` runs it headless. |
| `crates/halid-wasm` | `halid-state` compiled to WebAssembly, for the UI's mock backend. |
| `crates/halid-cli` | Headless batch conversion ([cli.md](cli.md)) and the golden-image harness. |
| `app` | The desktop app: a Tauri 2 shell around the React UI in `ui/` (see [ui/README.md](../ui/README.md)). It runs the UI on `halid-engine`, and serves its previews to the webview through the `fc://` scheme (§9.4). |

## Tests and benchmarks

```sh
cargo test --workspace                           # unit, synthetic, CLI and golden tests
cargo run --release -p halid-cli -- golden check    # golden cases (see tests/golden/README.md)
FC_RAW_SAMPLES=<dir> cargo test --release -p halid-raw --test decode real_samples -- --nocapture
cargo bench -p halid-core --bench pipeline          # tile/detail/24 MP stages 6-10
cargo bench -p halid-engine --bench preview         # a keypress's tile and detail, an import
FC_BENCH_RAW=<24MP raw> cargo bench -p halid-cli --bench export
cargo run --release -p halid-engine --example perf -- <24MP raw>   # M1's targets on a 36-frame roll
cd ui && npm run e2e         # the UI's keyboard tests in Chrome, on the mock backend
cargo build --release -p halid-cli && cd ui && npm run app:build:e2e && npm run e2e:app   # the real app (SPEC §12)
```

[performance.md](performance.md) has M1's measurements against
SPEC §11.

## The README's pictures

The screenshots and the walkthrough in the README (`docs/images/`) come from the real app, on two rolls of real
negatives that aren't in the repository. `ui/e2e-app/readme.shoot.json` names them: the folders, how each frame is
turned, what each still shows and the walkthrough's keys. To take them again, after a change to how the app looks:

```sh
cd ui && npm run app:build:e2e
HALID_SHOTS_PHOTOS=<folder holding the rolls> npm run readme:shots
```

It imports a copy of each roll into a library of its own, with the flat-field the import finds in the folder, plays
the walkthrough and takes the stills (`e2e-app/readme.shots.ts`), then frames them and writes WebP
(`scripts/readme-media.mjs`, which needs libwebp's `cwebp` and `img2webp`: `brew install webp`). Your own photos never
leave your disk unless you commit the pictures; leave out of the shoot file any frame with someone in it who didn't
ask to be in a README.

## Releases and updates

Releases are made with [Knope](https://knope.tech) (`knope.toml`):

1. **Each pull request** that changes something users notice adds a change file (CONTRIBUTING.md, "The changelog").
2. **On every merge to `main`,** `.github/workflows/prepare-release.yml` runs `knope prepare-release`. It opens, or
   updates, the release pull request *chore(release): prepare &lt;version&gt;* from the `release` branch. The version is
   raised in `Cargo.toml`, `Cargo.lock`, `ui/package.json` and its lock, the version's section is added to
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

The repository must let GitHub Actions open pull requests: *Settings → Actions → General → Workflow permissions →
Allow GitHub Actions to create and approve pull requests*. GitHub doesn't run CI on a pull request Actions opened; the
release's build checks it instead.

### Signing on macOS

macOS builds are signed with Halid's own self-signed certificate, "Halid Signing", the same for every release
(NFR-DIST-01). There's no Apple Developer account, so the app isn't notarized. A signature that stays the same lets
macOS keep what it allowed Halid (the Documents folder, a drive) across updates; an ad-hoc signature changes with
every build. `install.sh` installs only an app signed with it. To set it up, once, on the Mac you keep the key on:

```sh
cd ui
npm run signing:identity                     # makes ~/.halid-signing: the key, its certificate and a keychain
npm run -s signing:identity -- --requirement # the line to pin in install.sh
```

1. Put that line in `install.sh` as `REQUIREMENT`, in a pull request. From then on `npm run app:build` refuses to
   sign a build that doesn't meet it.
2. Add the certificate and its password as the repository's Actions secrets:
   ```sh
   base64 -i ~/.halid-signing/halid-signing.p12 | gh secret set MACOS_SIGNING_P12 -R halid-app/halid
   gh secret set MACOS_SIGNING_P12_PASSWORD -R halid-app/halid < ~/.halid-signing/p12.password
   ```
3. Back up `~/.halid-signing`. A new certificate is a new signature: every Mac would ask again for what it allowed, and
   `install.sh` would refuse the new builds until it's pinned.

`npm run app:build` signs with the certificate when `~/.halid-signing` has it (`HALID_SIGNING_DIR` points elsewhere),
and ad hoc when it doesn't. Its keychain is never left on the keychain search list. The release workflow imports the
secrets and sets `HALID_SIGN=required`, so a release is never signed ad hoc once they're there.

The app can update itself (NFR-DIST-02). Tauri signs each update with the project's private key, and the app checks
the signature against the public key in `app/tauri.conf.json` (`plugins.updater.pubkey`, minisign key
`73F12CC38FE9B0A4`). It was set up once, like this:

```sh
npx tauri signer generate -w ~/.tauri/halid.key   # asks for a password; prints the public key
```

1. Put the public key in `app/tauri.conf.json` as `plugins.updater.pubkey`, in a pull request.
2. Add the private key's contents and its password as the repository's Actions secrets `TAURI_SIGNING_PRIVATE_KEY`
   and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`. Keep the key file somewhere safe: an update the app can install can only
   be signed with it.

With the secret set, `npm run app:build` adds `app/tauri.updater.conf.json`, so each bundle's update is signed, and the
release gets `latest.json` (`ui/scripts/update-manifest.mjs`). The app reads it from the latest published release.
Without the secret the bundles aren't signed as updates, and the release has no `latest.json`. A build from source has
the public key too, so it takes the official releases' updates when its user turns them on.

