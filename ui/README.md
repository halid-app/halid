# Halid UI

The desktop UI (SPEC §5, §6.11, §6.12, §7, §10), rebuilt in React from the Claude Design handoff in
`../docs/design/handoff/` (the v6 prototype the comparison scripts use, v7's export screens, `design-tokens.json`). Every rule is the backend's (SPEC §9.3):
the UI sends commands and renders the events that come back. In the desktop app (`pnpm run app:dev`, the Tauri shell in
`../app`) the backend is the engine, `halid-engine`, on real files, and frames are its converted previews (`fc://`, SPEC §9.4).
Everywhere else (`pnpm run dev`, the tests, the prototype comparison) it is the mock: the real core, `halid-state`, compiled
to WebAssembly (`../crates/halid-wasm`), on sample data.

## Stack

React 19 · TypeScript · Vite · Tailwind CSS v4 · zustand · Radix UI (dialogs) · date-fns · class-variance-authority.
Vitest and Testing Library for unit tests, Playwright (the system Chrome, and its own WebKit) for end-to-end and design comparison.
IBM Plex is bundled with `@fontsource`: the app runs offline (NFR-PRIV-01).

## Scripts

From the repository's root, the [justfile](../justfile) runs these by name (`just dev`, `just check`, `just e2e`). What each
script does:

| Command | What it does |
|---|---|
| `pnpm run wasm` | Build the mock backend's core (`halid-wasm`) to `src/backend/mock/halid_wasm.wasm`. `dev`, `build`, `test` and `e2e` run it first; it needs Rust with the `wasm32-unknown-unknown` target |
| `pnpm run dev` | Dev server on http://127.0.0.1:5173, or the port in `HALID_UI_PORT` |
| `pnpm run build` | Typecheck and production build to `dist/` |
| `pnpm test` | Unit and keyboard-behaviour tests (Vitest) |
| `pnpm run e2e` | Keyboard end-to-end tests in Chrome and WebKit, on the mock (Playwright, SPEC §12) |
| `pnpm run app:build:e2e` | The desktop app for the real-app tests: the `e2e` feature (an embedded WebDriver server, except on Windows, which uses `tauri-driver`), in `../target/e2e/release/` |
| `pnpm run e2e:app` | The real-app tests (`e2e-app/`, WebdriverIO): six specs on that build (keyboard, GPU previews, Edit, relink, export, persistence), its saved files checked. They need `halid-cli` built (`just build-cli`) for their fixture. `e2e:app:edit`, `:export` and `:library` are the performance tests (`FC_PERF_RAW`) |
| `pnpm run check` | Tokens up to date, Prettier, typecheck, lint, unit tests |
| `pnpm run tokens` | Regenerate `src/styles/tokens.css` and `DESIGN.md` from `design-tokens.json` |
| `pnpm run lint` / `pnpm run format` | ESLint / Prettier (sorts Tailwind classes) |
| `pnpm run app:dev` | The desktop app (`../app`, Tauri) in a native window, on the dev server, with hot reload |
| `pnpm run app:build` | A release build of the desktop app, with installers in `../target/release/bundle/` |
| `ppnpm run tauri <command>` | Any other Tauri CLI command, run on `../app` |

## Layout

```
src/
├── backend/     the one way to the backend: the contract generated from Rust (contract.gen.ts), the client
│   │            (commands one at a time, each resolved once its events are applied), how frames are drawn;
│   │            tauri.ts, the desktop app's (Tauri commands, a channel to the engine, fc:// previews);
│   │            latency.ts, in development, the time from a correction key to its image on screen
│   └── mock/    the mock backend: halid-state as WebAssembly, a simulated disk and shell, fake renders
├── mock/        the mock's data: the sample library as schema v2 files, and the faked pipeline (CSS-filter looks,
│                generated histograms, picsum photos). Only src/backend/mock may import it (a lint rule says so)
├── domain/      presentation: labels (states, processes, formats, filters, sorts), dates, the exposure verdict
├── store/       data.ts, the backend's data, changed only by its events; app.ts, the UI's own state in slices
│                (mode, zoom, export, import, pickers, library, roll …) with the actions that send commands; the
│                session, the failure screen's, DOM focus helpers
├── commands/    every command the keys, the palette and the menus run, by area: what it's called and when it applies
├── controls/    the backend's controls registry as rows: Edit's sidebar, the roll page's Conversion section, the
│                Export tab, Preferences
├── keys/        the global key dispatcher and the key maps: the Letters and Numpad presets, the active one from
│                the preferences (matched by e.code, SPEC §7)
├── gpu/         GPU preview mode (§9.4): the engine's density and look formats, the WebGL2 renderer, the self-test
├── hooks/       small React hooks: a field's draft, the window's size
├── lib/         helpers without React: class names, drags, paths, search, settling values, sizes, the trackpad
├── test/        driving the app by keyboard in tests, on the mock backend
├── ui/          the design system: Button, Badge, fields, Segmented, Slider, KeyCap, Frame, the film strip, hint
│                lines, ScreenLayout … Plain: what it shows comes in as props, never from the store, the commands
│                or the backend (a lint rule says so). What more than one area uses, and only that
├── features/    everything else, by area, each component beside the one that uses it. Components keep the
│                names of the prototype's data-component attributes, in both ui/ and features/
│   ├── app/          what every screen shares: the dialog shells (sheets, libraries, confirmations), the
│   │                 command palette, the status line, tips, the error boundary, the page header
│   ├── library/      the library: top bar, filters, roll rows, sleeves, thumbnails
│   ├── roll/         the roll page: its details, the scan list, the stock and date pickers
│   ├── import/       the import wizard and the scan-setup library
│   ├── scan/         Review and Edit: the light table, strips, rails, overlays, Edit's sidebar, the recipes
│   ├── export/       the export dialog, its queue and toasts, the presets
│   ├── controls/     the controls registry's rows (src/controls) as fields and sliders
│   ├── help/         Help, the shortcut sheet, the welcome, what's new, the licences, the flat-field guide
│   └── preferences/  Preferences and the key map
├── pages/       LibraryPage, RollPage, ImportPage, ScanPage (Review and Edit)
└── styles/      design-tokens.json (from the handoff), generated tokens.css (a Tailwind @theme), index.css
```

Design tokens become Tailwind utilities: `bg-app`, `text-fg-muted`, `border-line`, `text-accent`, `rounded-control`,
`h-header`, `text-label` and so on. Tailwind's default palette is removed, so only the design's monochrome
palette and the one accent exist. A test fails if a type-scale name ever collides with a colour name.

## Comparing against the prototype

The prototype needs a local HTTP server (its runtime fetches the file itself):

```sh
python3 -m http.server 8765 --bind 127.0.0.1 --directory ../docs/design/handoff
pnpm run dev
node scripts/shots.mjs proto && node scripts/shots.mjs app   # the 13 review states, 1440×900
node scripts/diff.mjs                                        # % of pixels that differ + .shots/diff/*.png
node scripts/scenarios.mjs proto && node scripts/scenarios.mjs app && node scripts/diff.mjs --dir scenarios
node scripts/layout-diff.mjs 04                              # element boxes that differ by > 0.5px
```

The app has no test UI: `scripts/jumps.mjs` reaches each of the prototype's 13 "SCREENS" states in the app
with the same keys and clicks a user would use. At the time of writing all 13 screens and 23 interaction scenarios are within 0.5% of the prototype, most at
0.00%. The remainder is the notes line, which uses IBM Plex Sans's real italic where the prototype's browser
synthesises one, and single glyphs whose hinting differs between Google Fonts' and fontsource's Plex builds.

Each script follows `HALID_UI_PORT`, as the dev server does, or takes `APP_URL` to point at another dev server.

## Deliberate differences from the prototype

- **Frames per variant** (SPEC §6.12): each variant keeps its own frames, so opening "warm" shows its own
  12/36 accepted and counts are always live. The prototype kept one frame list per roll.
- **Undo and redo per frame** (FR-LAB-11): in Review and Edit, `Ctrl Z` and `Ctrl ⇧Z` act on the active frame's
  own history; a strip accept undoes as one change from any frame it changed. Elsewhere they bring back a deleted
  variant. The prototype had one undo for everything.
- **A scan reopens where it was left** (FR-DATA-04), not at its first open frame.
- **The filters' row** shows when asked for (`f`) or while a filter is on (FR-LIB-10); the prototype always showed
  it. An empty library shows only Import.
- **Month headings** (FR-LIB-14) over the rolls in both views, sorted by a date, instead of the prototype's day
  heading over rolls shot on the same day; those still sit closer together. A long library has a month rail.
- **An offline roll can't be opened** until its drive is found: its RAW files and settings are on the drive. Its
  thumbnails and metadata stay in the library, and "Locate…" looks for the folder again.
- **`Ctrl D` duplicates** the selected variant (FR-VER-02); a variant from auto is in the command palette.
- **While `\` is held** the histogram keeps showing the current settings: it comes from the backend's render.
- **A custom stock** is entered with its process and ISO, in a short form in the stock picker; the prototype added
  every one as C-41 at ISO 400.
- **Preferences** come from the backend (`preferences.json`): the palette switches the key preset (Letters or
  Numpad, §7.3) and turns the density or colour keys round (FR-LAB-05). Readouts show the steps the user's way.
- **Import** sums up the folder in the backend: 37 RAW files in the mock, one of them a flat-field, so 36 frames
  when it is the scan's flat. There is no leader detection. A new scan is added to the roll selected in the
  library. The scan setup starts from the last used one, the flat-field is checked (FR-LENS-03), and a dropped
  folder starts an import. The progress counts the frames as the backend reads them: the camera's previews show
  at once, and the converted frames once the roll's film base is known. The prototype filled in frames on a timer.
- Dialogs use Radix (focus trap, portal, aria). Esc stays with the global dispatcher, keeping the rule
  "close the overlay first, otherwise go back to the page you came from".
- "Today" in the date picker is the real date; the prototype fixed it to 30 Sep 2026.
- One EV format everywhere, as the handoff's exposure rules state (`+0.8`, `−1.2`, `±0.0`). The prototype's
  verdict text still wrote `+0.0`/`−0.0` for near-zero values while its captions wrote `±0.0`.
- A new roll's default name takes its month from the shot date (the backend names it).
- With every roll removed, the roll dialogs aren't mounted (the prototype would have nothing to show).
