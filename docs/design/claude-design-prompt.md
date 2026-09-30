How to use this file: paste everything below the line into Claude Design
(claude.ai/design), and attach 6–12 converted frames if you have them. The
product decisions behind this brief are in `SPEC.md` §5, §6.11, §6.12, §7 and §10.

---

# Design brief: film-converter

Design a desktop app for film photographers who "scan" their negatives by
photographing them with a digital camera. The app turns those RAW files into
finished photos and keeps an archive of every roll. It is a desktop app
(macOS, Windows, Linux) that renders in a web view and will be built in React.
Design for windows from 1280×800 up to 2560×1440. Dark only.

The core idea: working a roll should feel like running a lab scanner such as
a Fuji Frontier. The app auto-corrects every frame; the user taps keys to
nudge density and color in fixed steps, presses Enter to accept, and moves
on. Keyboard-first, but everything must also work with a mouse.

## Visual direction

- Minimal, all black and monochrome. Near-black backgrounds; greys for text,
  lines and inactive controls. The only color on screen is the photos and one
  accent: orange.
- Use orange sparingly: keyboard focus, the active-frame marker, primary
  actions, and values that differ from their default.
- Orange must never touch a photo: no orange borders, glows or fills around
  or behind a frame. Orange next to a photo makes it look cooler and throws
  off the user's color corrections. Mark the active frame on the film edge
  instead (a marker plus the frame number), or with a thin neutral line.
- Photos sit on black by default. Include a "surround" setting with dark-grey
  and mid-grey options for critical color work.
- Film is the visual language: frames sit in black film strips with sprocket
  holes (35mm) or a plain edge (120), with edge print (frame numbers like
  12, 12A and the stock name) in a muted orange, like real edge markings.
  Keep it restrained, not skeuomorphic.
- Numbers (step readouts, dates, counts) use tabular or monospace figures.
  States are always written as text (AUTO, CORRECTED, ACCEPTED, SKIPPED),
  never shown by color alone.

## Concepts

- **Roll**: one physical roll of film. Metadata: film stock, format (35mm,
  half-frame, 120 in 6×4.5 / 6×6 / 6×7 / 6×9), shot dates (optional start and
  end), camera, lens, notes.
- **Scan**: one scanning session of a roll, meaning a folder of RAW files, with
  a scan date. A roll can have several scans (re-scans with a better setup).
- **Variant**: one set of corrections on a scan, like a virtual copy (for
  example "neutral" and "warm"). One scan + variant is the roll's **pick**,
  the version the library shows.
- **Strip**: a run of frames as negatives are cut for a binder sleeve:
  6 frames for 35mm, 12 for half-frame, 4 for 6×4.5, 3 for 6×6 and 6×7,
  2 for 6×9.
- **Corrections**: five integer steps from the auto result: D (density),
  C (cyan), M (magenta), Y (yellow), K (contrast), shown as a readout like
  `D+2 C0 M−1 Y+1 K0`. 0 means "as auto-corrected". `+D` is darker.
- **Frame states**: AUTO, CORRECTED, ACCEPTED, SKIPPED.

## Screens

1. **Library, strips view.** Rolls stacked vertically, newest first. Each
   roll has a one-line header (name, stock, format, shot dates, number of
   scans, "36/36 accepted") and its frames as a horizontal film strip that
   scrolls sideways. A minimal top bar for sorting (shot date, scan date,
   stock, name), search and "Import".
2. **Library, sleeve view.** Each roll becomes one archival sleeve page from a
   binder: its strips laid out in rows (6 frames per row for 35mm, 3 for 6×6,
   and so on). The pages flow in a grid. Opening a roll shows its page full
   size.
3. **Roll page.**
   - A metadata form:
     - A film-stock picker: a catalog you can search as you type, such as
       "Kodak Portra 400 · C-41 · ISO 400", plus "Add custom stock".
       E-6 stocks can be picked but are marked "not supported yet".
     - Format, and a shot-date range (optional; a single day or a range).
     - Camera, lens and notes.
   - The list of scans. Each shows its scan date, scan setup, frame count and
     progress, and its variants, with the pick marked.
   - Actions: open, new scan, new variant, set as pick, and remove from the
     library. Removing never deletes any files.
4. **Import.** Choose a folder → "New roll" or "Add as a new scan of an
   existing roll" → metadata (the scan date is prefilled from the files'
   capture time) → scan setup / flat-field frame. The flat-field frame is
   recommended: skipping it shows a non-blocking notice. Finally, import
   progress, with thumbnails appearing as they're ready.
5. **Scanning view (the heart of the app).**
   - A slim header: roll, stock, scan, variant, C-41/B&W, levels mode, a
     "No flat-field" badge when there's no flat, and "14/36 accepted".
   - The middle shows **one film strip** (6 frames for 35mm; 3 for 6×6), as
     large as the window allows. The active frame is marked on the edge.
     Each frame shows its state and a small readout.
   - Along the bottom, a **control deck**:
     - The active frame's D/C/M/Y/K readout, large, with non-zero values
       highlighted. On B&W rolls C/M/Y are greyed out.
     - An RGB histogram of the active frame, with clipping indicators at both
       ends.
     - A roll navigator: the whole roll as a tiny strip with state ticks and a
       bracket around the current strip.
     - A key-hint line.
   - **Design two variations of the deck** so they can be compared.
   - Also show the single-frame mode (`V`).
6. **Detail view** (`Z`). One frame as large as possible. The controls are
   grouped along the bottom (Film, Base, Levels, Tone, Color, Lens, Crop,
   Export), with a histogram and a thin filmstrip for navigation.
7. **Overlays and states**:
   - The keyboard shortcut sheet (`?`).
   - The export dialog, which warns about frames that haven't been accepted.
   - An offline roll (its drive is disconnected): cached thumbnails,
     "Locate…".
   - An empty library, and a B&W roll.

## Keyboard (please make these work in the prototype)

Letters are for a US QWERTY keyboard. The app matches keys by position, so
the same keys are used on other layouts.

| Keys | Action |
|---|---|
| `Q` / `A` | D + / − (darker / lighter) |
| `W` / `S` | C + / − |
| `E` / `D` | M + / − |
| `R` / `F` | Y + / − |
| `T` / `G` | K (contrast) + / − |
| `Shift` + the keys above | ×4 steps |
| `Backspace` | Reset the frame to auto |
| `Enter` / `Space` | Accept and go to the next frame |
| `=` | Copy the previous frame's corrections |
| `X` | Skip the frame |
| `←` / `→` | Previous / next frame |
| `↑` / `↓` | Previous / next strip (scanning); previous / next roll (library) |
| `V` | Strip ↔ single frame (scanning); strips ↔ sleeve (library) |
| `Z` | Scanning view ↔ detail view |
| `\` (hold) | Show the before image |
| `Ctrl+[` | Back one level |
| `Ctrl+L` | Library |
| `?` | Shortcut sheet |

The image changes can be faked, for example with CSS filters: D changes
brightness, C/M/Y shift the color, and K changes contrast.

## Sample data

- Kodak Portra 400 · 35mm · 36 frames · shot 12–19 Aug 2026 · two scans (the
  second with a new flat-field) · variants "neutral" (the pick) and "warm".
- Ilford HP5 Plus · 120 6×6 · 12 frames · shot 3 Jul 2026 (a B&W roll).
- CineStill 400D · 35mm · half corrected (14/36 accepted) · no flat-field.
- Kodak Tri-X 400 · 35mm · offline.

I'll attach real converted frames. If they're missing, use varied, natural
placeholder photos.

## What I'd like back

- A clickable prototype of screens 1–7 with the keys above working.
- Two variations of the scanning view's bottom deck.
- The design system behind it: color and type tokens, spacing, and clearly
  named components (film strip, frame, step readout, histogram, state badge,
  roll navigator, stock picker, date-range field, buttons, overlays), so they
  can be synced into the React codebase later.
