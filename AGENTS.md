# Working on Halid

This file is for coding agents, and for anyone briefing one. It says how this
code base is meant to be thought about, and where the traps are. It doesn't
repeat the documents that hold the facts; read them where your change touches
them:

- [SPEC.md](SPEC.md): what the app does and why. Code, issues and PRs refer to
  it by requirement ID (`FR-GEO-03`, `NFR-REL-02`) and section (`§9.3`).
- [CONTRIBUTING.md](CONTRIBUTING.md): issues, branches, pull requests, commit
  messages, change files, the tests.
- [docs/building.md](docs/building.md): building, the workspace, the real-app
  tests and the benchmarks.
- [ui/README.md](ui/README.md): the UI's stack, scripts and folder layout.

Halid turns camera-scanned film negatives into positives, a whole roll at a
time, from the keyboard, the way a lab operator runs a scanner. Rust does the
work; a React UI in a Tauri shell shows it.

## How to think about a change

- **Be curious.** Find out why something is the way it is before you change
  it: the code around it, its history (`git log -S`, `git blame`, the PR that
  made it) and the spec. Don't stop at the first answer that works: try it,
  measure it, and look at how others solved it, in this code base, in
  libraries, and in the craft itself (film, lab scanners, colour science).
  Chase what looks odd, such as a number that doesn't add up or a test that
  passes too easily: it is often the real problem. Ask the maintainer what
  would change the work, and leave what you learned where the next one will
  find it: the PR, an issue, a comment that says why.
- **Design first, and pick the cleanest design, even when it's harder.**
  Before writing code, name its shape: the layers, where the truth lives, what
  is data and what is behaviour, and why that's the clean one. When a shortcut
  tempts, take the clean path and name the trade-off in the PR.
- **Don't hold back from a hard change that really adds value.** A new layer,
  a large refactor, redoing something that works but is shaped wrong: when it
  makes the code clearly better, its size is no reason to settle for a patch.
  Inside your piece, take it on and say what it cost; outside it, file an
  issue that makes the case. Value is the test: a hard change that only moves
  things around isn't worth making.
- **Look for a package before writing your own.** For any problem a library
  might solve, search for what exists (npm, crates.io, CLI tools) and weigh
  whether it really fits. Say what you found and what it would add, or why it
  doesn't fit. Then **ask before installing or adding it**, every time, and
  wait for a yes; meanwhile build the rest, and say in the PR what waits on
  the answer. When one fits, writing your own instead is the maintainer's
  call too: ask, don't decide it to save the question. A crate already in
  `Cargo.lock` through another one is still a new direct dependency to ask
  about; say that it brings no new code or licence. A new crate must pass
  `just deny`.
- **One source of truth; derive the rest.** Knowledge written twice drifts.
  Here, for example:
  - every setting is declared once, in `halid-state`'s controls registry, and
    Edit's sidebar, the roll page and Preferences are built from it;
  - every user action is a command with an id (`frame.accept`). Keys, the
    palette, menus and buttons all run it, and key hints come from the key
    map, so a key and its button can't drift apart;
  - the UI's types are generated from Rust (`contract.gen.ts`), and its
    design tokens from `design-tokens.json`;
  - the browser build runs the real rules: `halid-state` compiled to
    WebAssembly, not a copy of them in TypeScript.
- **Data, not branches.** A table saying what each case is beats a chain of
  ifs deciding it: the key maps, the overlays (`store/overlays.ts`), the
  import's steps (`IMPORT_STEPS`), `SURROUNDS`. A new case should be a new
  row.
- **Let the compiler and the linter hold the rules.** Exhaustive `match`es
  rather than `unreachable!`; types that can't hold a wrong state (a RAW
  `Layout` carries its `Mosaic`); a rename that makes every old use a type
  error; lint rules for the UI's layers. A rule kept only in a comment gets
  broken.
- **The spec follows the code.** A change of behaviour updates SPEC.md in the
  same PR. A requirement ID is never reused: a dropped one is retired. The
  spec says what and why; a number the code owns (a tuned threshold, a
  table of keys) is pointed at, not copied, or the two drift apart. It links
  an issue only for what isn't built yet (E-6 film, #2), and the PR that
  builds it puts what was built in the link's place. What's built carries
  no issue number: the commit that wrote the line has it (`git blame`).
  `just check` refuses one that isn't a full link.
- **Stay inside your piece.** What you find outside it (a bug, a slow path, a
  flaky test, a clean-up) becomes an issue, named in your PR. It doesn't widen
  the PR.

## The structure, and why

### Pure in the middle, I/O at the edge

The app's rules are a pure state machine, so they're tested without files, run
in a browser, and behave the same everywhere. Everything that touches the world
is a thin shell around them.

| | |
|---|---|
| `halid-core` | the pipeline (§8) and the data model (§9.6): pure computation, no I/O, no UI |
| `halid-raw` | RAW decoding through rawler, whose LGPL-2.1 licence keeps it in this one crate |
| `halid-io` | files: writers, ICC profiles, the scan and library files, migrations, atomic writes |
| `halid-state` | the rules: one input (a command from the UI, or a fact from the shell) in; a reply, one batch of events and the side effects out. No I/O, so it builds to WebAssembly |
| `halid-engine` | the shell: runs `halid-state` on its own thread, carries out its effects, reports what it found as facts |
| `halid-wasm` | `halid-state` for the UI's mock backend |
| `halid-cli` | headless conversion and the golden-image harness |
| `app/` | the Tauri shell: commands in, event batches out, previews over `fc://` |
| `ui/` | the React UI |

What follows from it:

- **A rule goes in `halid-state`.** The engine does the I/O and turns what it
  found into facts; the core decides. The shell may read the core to carry
  out an effect, never to decide one: a decision taken in the shell (which
  name to set a folder's settings aside under, whether a read is stale)
  isn't in the browser build, so the mock has to copy it. The UI sends
  commands and renders events: it never computes a correction and does no
  maths on the picture's geometry, its crop, corners, turns and aspect (the
  core sends overlays in normalised coordinates). Laying out its own widgets
  in screen pixels is the UI's, and so is a draft the hand moves (crop
  mode's box) as long as the core fits it and anything that reaches a
  frame's history goes through the core.
- **An effect carries everything the shell needs,** so the shell keeps no copy
  of the state. An `Effect` nobody handles fails to compile, in the engine and
  in the mock. New work adds no `ShellCommand` and no core accessor: what
  needs I/O first is a command whose effect asks for it and whose fact
  answers. #356 moves the rest.
- **One ordered stream.** Each input gives one numbered batch of events, which
  the UI applies as one change; a command's `await` resolves once its batch is
  applied.
- **Stale work is dropped by revision.** Renders and analyses carry one, and
  the core ignores a report older than the latest it asked for.
- **Derived data isn't history.** Detections and roll levels are worked out
  again, never undone.
- **The contract is generated.** Change a type that reaches the UI, or its doc
  comment, and regenerate `ui/src/backend/contract.gen.ts` (below). Never edit
  it by hand.

### The UI

The folders are in [ui/README.md](ui/README.md#layout). The thinking behind
them:

- `store/data.ts` is the backend's data and changes only through its events.
  `store/app.ts` is the UI's own state, in slices that each get one
  `SliceHost`.
- `src/ui` is the design system: plain (state and actions come in as props)
  and shared by more than one area. A lint rule keeps it off the store, the
  commands, the backend, the features and the pages.
- Everything else lives in `features/<area>/`, **beside its only user**. A
  component moves to `src/ui` when a second area needs it, not before. (Atomic
  design's layers were tried and dropped: they sorted components by size, not
  by where they're used.)
- `src/mock` is reached only through `src/backend/mock` (a lint rule): the UI
  sees the backend's interface, never its data.
- Components keep the design handoff's `data-component` names. The e2e tests
  and the prototype comparison select by them.
- Keyboard first: the global dispatcher (`src/keys`) owns the keys, matched by
  `e.code` through the active key map. Elements don't take key handlers of
  their own (a lint rule).
- A command's `enabled` says whether it can run now, never which page,
  mode or list is open: that's its scope's job, in the key map. #358 moves
  the commands that still mix the two.
- A command's title is its name in the palette and the menus. A button may
  say it for its place, shorter or with what's on screen (*Choose another
  folder…* once one is shown), and the shortcut sheet may add where its
  keys work (*(import)*). Both name the same action: a button that does
  something else runs another command.
- Only the design's tokens exist as Tailwind utilities (`bg-app`,
  `text-fg-muted`, `text-body`); Tailwind's default palette and type sizes
  are removed. Every size comes from a scale: a step of the type scale
  (`text-label`), a size, radius or shadow token (`h-keycap`,
  `rounded-control`, `shadow-toast`), or Tailwind's spacing scale (`h-5.5`).
  A lint rule refuses a size in px (`text-[13px]`, `h-[22px]`). A size the
  scale lacks is a new step in `design-tokens.json`, said to the design.

## Code style

- **Write like the code around it:** its names, its idioms, its comment
  density.
- **Rust:** rustfmt (`just format`) at its defaults, and clippy clean with
  `-D warnings`. The libraries' errors are `thiserror` enums; `anyhow` stays
  in the CLI.
- **TypeScript:** Prettier (`just format`).
- A commit that only reformats goes in `.git-blame-ignore-revs`.
- **Names** come from the spec's glossary (§15): roll, scan, variant, frame,
  capture, flat-field, pick, recipe, strip, sleeve, the Lab steps. The same
  word in the code, the UI and the docs.
- **Comments say what the code can't.**
  - Keep: the why; units, ranges and coordinate spaces; SPEC references
    (`FR-GEO-03`, `§8`); directives (`SAFETY:`, lint); module docs; the CLI's
    `--help` text; the issue number in a test that pins down a bug.
  - Don't write: a restatement of the name or the code below it; the same
    thing twice; history outside tests (issue and PR numbers, "the
    prototype", "used to"); lists of a file's contents, which go stale. An
    old form the code still reads is named by its shape or version
    (`<look>.jpg`, schema v3), not by time ("as they always were", "the
    size they had before").
  - Correct a wrong comment when you see one. The density here is deliberate
    and mostly earned: don't sweep comments out, and don't pad them in.
- **Prose** (docs, PR descriptions, issues, UI text, change files): plain words
  and short sentences, British spelling (colour, behaviour, licence). Say what
  changes for the person first, then how. The README is for photographers and
  may sell; technical detail belongs in `docs/`, CONTRIBUTING and the SPEC.
  Check every claim against the app, and promise no speed you haven't
  measured.

## How work is delivered

- **One piece per branch, worktree and pull request.** Branches are
  `<milestone>/<piece>` (`m4/library-months`). Work in a worktree of your own
  (`git worktree add <path> -b m4/<piece> origin/main`), not in a checkout
  someone else is using. A piece that builds on an unmerged one is stacked:
  its PR targets that branch. Each PR in a stack keeps the rules on its own,
  since it may be merged alone: don't leave a shortcut for the next one to
  take out.
- **A piece the maintainer asks for in the session needs no issue first;**
  its PR says what was asked. Something you found and want to work on gets
  its issue first, so the case is made before the work.
- **Finish with a pull request.** Commit, push and open it: the maintainer
  reviews pull requests, not working trees. Check `git diff --cached
  --name-only` before every commit.
- **Decide, and say so.** Where the issue leaves a choice open, take the
  sensible default and list it under *Calls made* rather than stopping to
  ask. Ask about what only the maintainer can decide: a new package, the
  licence, accounts and secrets, merging.
- **Never merge, never push to `main`, never force-push a pushed branch:** add
  a fix commit instead. `main` changes only by a merge commit on GitHub, when
  the maintainer says so. A hook refuses pushes to `main`.
- **Commit messages** are Conventional Commits, with CONTRIBUTING.md's types
  and scopes. The `commit-msg` hook checks them (`just setup` installs it
  once per clone). No AI co-author lines.
- **The PR description** follows the template: *What changes*, *Calls made*
  (the choices a reviewer might make differently), *Tests* (what ran, with
  its numbers, and what didn't, with why), *Changelog*. Add *Found, not
  fixed* with the issues you filed, and *Decided in the session* with what
  the maintainer settled while you worked: reviews happen in the session,
  so the PR is the only record of them.
  - *Calls made* holds real choices only. Following a rule isn't one, nor
    is the commit type, the change file's kind, the number of commits, or
    "no package" when none was in question: leave those out.
  - While CI can't run (its checks stop at once, or show none), the gate
    is all of `just check`, run locally before every push: give its
    result under *Tests*, and say that CI didn't run.
- **A change users notice adds a change file** (`.changeset/<slug>.md`, see
  CONTRIBUTING's "The changelog") in the same commit. Otherwise add the
  `no changelog` label yourself and say why under *Changelog*; the
  maintainer takes it off in review if they disagree.
- **A change to frame detection shows its numbers:** `just golden-detect`
  before and after, on the synthetic captures and on the real rolls of a
  local manifest when there is one (tests/golden/README.md).
- **A refactor proves it changed nothing.** One commit per item, each building
  on its own. Compare the outputs with the base's: exported pixels and decoded
  RAWs bit-identical, the UI's screenshots (`ui/scripts/shots.mjs`,
  `scenarios.mjs`) at 0.00%, `halid --help` byte-identical. Put the numbers in
  the PR. A refactor commit inside a larger PR proves it the same way:
  "the tests still pass" isn't the comparison.

## Before you push

The commands are in the [justfile](justfile):

```sh
just check   # the spec's issue links, the Rust's format, clippy, the Rust tests, the contract and the UI's checks, as CI runs them
just e2e     # read "Ports" below first
```

Run what your change touches: `just` lists each check on its own, and the
real-app tests and the benchmarks
([docs/building.md](docs/building.md#tests-and-benchmarks)). A Rust type or
doc comment that reaches the UI changes the contract: regenerate it with
`just contract-update` and commit the result.

## Traps

- **Real photos and the real library.** Import writes a scan's state
  (`.halid/`) next to its RAW files, so never point the app, a test or the CLI
  at someone's scans in place: work on a copy. The app keeps its library in
  the user's data directory: set `HALID_DIR` to a scratch directory to stay
  off it (`just dev` and `just run` do), and run cargo tests that reach
  `halid_io::dirs` with a scratch `HOME` (and `CARGO_HOME`, `RUSTUP_HOME` set
  to the real ones). A lookup only reads; moving files happens at app start,
  never as a side effect.
- **Ports.** Vite's dev server is pinned to 5173, and the maintainer's is
  often running there: never stop a server you didn't start. Playwright reuses
  whatever answers on 5173, so `just e2e` from a worktree would quietly test
  another checkout. Start yours with `just web 5174`, run Playwright with a
  scratch config pointed at it (`baseURL`, `webServer.url`,
  `reuseExistingServer: false`), then delete the config. The prototype scripts
  take `APP_URL`.
- **One target directory per worktree.** Cargo names a workspace's path crates
  by their relative path, so two worktrees sharing a `CARGO_TARGET_DIR` can
  build each other's `halid-state`, and the mock's WebAssembly with it. Two
  Vite servers each need their own `cacheDir` too.
- **Windows.** The tests run there as well (CI: the contract and the UI's checks
  on pull requests, the Rust tests on `main`): no trailing spaces or dots in
  folder names, and compare paths inside saved JSON in their JSON form,
  backslashes escaped.
- **Licences.** The code is MIT OR Apache-2.0, and `deny.toml` lists the
  licences a dependency may have. rawler (LGPL-2.1) is the one exception, and
  stays inside `halid-raw`.
