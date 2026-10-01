# film-converter UI

The desktop UI (SPEC §5, §6.11, §6.12, §7, §10), rebuilt in React from the Claude Design handoff in
`../docs/design/handoff/` (the updated v3 prototype, `design-tokens.json`). It runs against mock data today, in a
browser or in the desktop app's native window (`npm run app:dev`, the Tauri shell in `../app`). The Rust backend plugs
in behind `src/store` and `src/mock` in later M1 pieces.

## Stack

React 19 · TypeScript · Vite · Tailwind CSS v4 · zustand · Radix UI (dialogs) · date-fns · class-variance-authority.
Vitest and Testing Library for unit tests, Playwright (the system Chrome) for end-to-end and design comparison.
IBM Plex is bundled with `@fontsource`: the app runs offline (NFR-PRIV-01).

## Scripts

| Command | What it does |
|---|---|
| `npm run dev` | Dev server on http://127.0.0.1:5173 |
| `npm run build` | Typecheck and production build to `dist/` |
| `npm test` | Unit and keyboard-behaviour tests (Vitest) |
| `npm run e2e` | Keyboard end-to-end tests in Chrome (Playwright, SPEC §12) |
| `npm run check` | Tokens up to date, typecheck, lint, unit tests |
| `npm run tokens` | Regenerate `src/styles/tokens.css` from `design-tokens.json` |
| `npm run lint` / `npm run format` | ESLint / Prettier (sorts Tailwind classes) |
| `npm run app:dev` | The desktop app (`../app`, Tauri) in a native window, on the dev server, with hot reload |
| `npm run app:build` | A release build of the desktop app, with installers in `../target/release/bundle/` |
| `npm run tauri -- <command>` | Any other Tauri CLI command, run on `../app` |

## Layout

```
src/
├── domain/      pure logic: types, frame-state rules, exposure verdict, formats, stocks, dates, library, export
├── mock/        stand-ins for the backend: seeded sample library, and the faked pipeline (CSS-filter looks,
│                generated histograms, picsum photos). Replaced by Tauri IPC and fc://preview (SPEC §9.3–9.4)
├── store/       zustand store (app.ts), derived-state hooks, command-palette commands, DOM focus helpers
├── keys/        the global key dispatcher and the key maps (matched by e.code, SPEC §7)
├── components/  atomic design, named after the prototype's data-component attributes
│   ├── atoms/        Badge, Button, KeyCap, StateBadge, MeterMark, Segmented, fields, Frame, SprocketBand …
│   ├── molecules/    KeyHintLine, StepReadout(Large), EdgePrint, Histogram, ExposureReadout, RollNavigator, StockPicker …
│   ├── organisms/    FilmStrip, LibraryRollRow, SleevePage, ScanHeader, ReviewGrid/Focus/Bar, EditDeck, dialogs …
│   └── templates/    ScreenLayout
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
npm run dev
node scripts/shots.mjs proto && node scripts/shots.mjs app   # the 13 review states, 1440×900
node scripts/diff.mjs                                        # % of pixels that differ + .shots/diff/*.png
node scripts/scenarios.mjs proto && node scripts/scenarios.mjs app && node scripts/diff.mjs --dir scenarios
node scripts/layout-diff.mjs 04                              # element boxes that differ by > 0.5px
```

The app has no test UI: `scripts/jumps.mjs` reaches each of the prototype's 13 "SCREENS" states in the app
with the same keys and clicks a user would use. At the time of writing all 13 screens and 23 interaction scenarios are within 0.5% of the prototype, most at
0.00%. The remainder is the notes line, which uses IBM Plex Sans's real italic where the prototype's browser
synthesises one, and single glyphs whose hinting differs between Google Fonts' and fontsource's Plex builds.

## Deliberate differences from the prototype

- **Frames per variant** (SPEC §6.12): each variant keeps its own frames, so opening "warm" shows its own
  12/36 accepted and counts are always live. The prototype kept one frame list per roll.
- Dialogs use Radix (focus trap, portal, aria). Esc stays with the global dispatcher, keeping the rule
  "close the overlay first, otherwise go back to the page you came from".
- "Today" in the date picker is the real date; the prototype fixed it to 30 Sep 2026.
- One EV format everywhere, as the handoff's exposure rules state (`+0.8`, `−1.2`, `±0.0`). The prototype's
  verdict text still wrote `+0.0`/`−0.0` for near-zero values while its captions wrote `±0.0`.
- A new roll's default name takes its month from the shot date; a new scan of an existing roll has that roll's
  frame count.
- With every roll removed, the roll dialogs aren't mounted (the prototype would have nothing to show).
