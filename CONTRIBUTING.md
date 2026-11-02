# Contributing

Thanks for helping. This is how changes are made here. [SPEC.md](SPEC.md) is
the product and technical spec: read the part your change touches first.
Everyone taking part follows the [code of conduct](CODE_OF_CONDUCT.md), and a
security problem is reported privately, as [SECURITY.md](SECURITY.md) says.

## Set up

Build as [docs/building.md](docs/building.md) says, then install the git hooks
once per clone:

```sh
sh .githooks/install
```

It puts two hooks into the clone's shared hooks folder, so every worktree has
them:

- `commit-msg` checks each commit message (below).
- `pre-push` refuses pushes to `main`.

Run it again whenever `.githooks/` changes.

## Issues, branches and pull requests

- **Start from an issue.** For a change that isn't small, open or pick an
  issue first, so the approach can be agreed. Ask there before adding a
  dependency.
- **One piece of work per branch and per pull request.** Branches are named
  after the milestone and the piece: `m4/contributing`.
- **Stacked pull requests:** a PR that builds on another one targets that
  PR's branch, not `main`. When the lower PR merges, its branch is deleted
  and GitHub moves the next PR onto `main`.
- **`main` changes only by merging a PR on GitHub, with a merge commit.**
  Squash and rebase merging are turned off.
- **The spec follows the code.** A change to behaviour updates SPEC.md in the
  same PR. Requirement IDs (`FR-…`, `NFR-…`) are never reused: a dropped
  requirement is retired.
- **Say what was tested.** The PR description lists the tests run, and the
  ones that weren't, with the reason.
- **Describe the change for users** with a change file (below), when it
  changes something they'll notice.

## The changelog

Each release's notes are written with the changes themselves: a pull request
that changes something users notice adds a **change file**, one short
Markdown file in `.changeset/`. [Knope](https://knope.tech) gathers them into
`CHANGELOG.md` when a release is prepared, and deletes them. The same notes
are the GitHub release's, the update Halid offers, and Halid's *What's new*,
shown once after an update and from Help.

```sh
cargo install knope        # once
knope document-change      # asks what kind of change it is and what it does
```

Or write the file by hand, e.g. `.changeset/rename-keeps-settings.md`:

```markdown
---
default: patch
---

# A RAW file renamed while Halid is open keeps its settings
```

- **`default:`** is the kind of change: `patch` for a fix, `minor` for
  something new, `major` for a change that breaks how people work today.
- **The heading** is the line users read: what changes for them, not how.
  Add a paragraph under it when one line isn't enough.
- **It's Markdown,** shown in the app too. A link to a file in the repository
  (`docs/cameras.md`) opens it on GitHub; a link to another site shows as
  text, and images and HTML don't show.
- **CI checks** that a pull request adds one. A change users won't notice
  (CI, tests, refactoring, docs for contributors) needs none: a maintainer
  labels the PR `no changelog`.

On every merge to `main`, Knope updates the release pull request
(`chore(release): prepare …`) with the next version and its changelog.
Merging that pull request releases it.

## Commit messages

Commits follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/):

```text
type(scope): description (#issue)

The body: what changed and why, wrapped at about 72 columns.

Footers, such as Closes #141, Refs: #137, or BREAKING CHANGE: …
```

**Type:**

| Type | For |
|---|---|
| `feat` | a new feature or user-visible behaviour |
| `fix` | a bug fix |
| `perf` | a speed or memory improvement |
| `refactor` | a code change that changes no behaviour |
| `test` | tests only |
| `docs` | documentation, the README, the spec |
| `build` | the build, bundles, dependencies |
| `ci` | the GitHub Actions workflows |
| `chore` | anything else, such as repository tooling |
| `revert` | undoing an earlier commit |
| `style` | formatting only |

**Scope:** the area the change is in. Leave it out when a change spans
several areas.

| Scope | Covers |
|---|---|
| `core` | `crates/halid-core`: the pipeline and the data model |
| `raw` | `crates/halid-raw`: RAW decoding |
| `io` | `crates/halid-io`: files, writers, colour profiles, migrations |
| `state` | `crates/halid-state`: the app's rules and its contract |
| `engine` | `crates/halid-engine`: the backend, previews, import, export |
| `cli` | `crates/halid-cli` |
| `wasm` | `crates/halid-wasm`: the UI's mock backend |
| `app` | `app/`: the Tauri shell |
| `ui` | `ui/`: the React UI |
| `spec` | SPEC.md |
| `release` | the release workflow, bundles, signing |
| `deps` | dependency updates |

**Description:**

- Use the imperative ("add", "fix", "turn"), and keep the subject to 100
  characters, with no full stop.
- Start lower-case, unless the first word is a name such as `K`, `SPEC` or
  `GPU`.
- End with the issue number in parentheses.

**Breaking changes** take a `!` after the type or scope, and a
`BREAKING CHANGE:` footer saying what breaks. Examples: a file format that
older builds can't read, a removed CLI flag, a changed default.

**No AI co-author lines.** Commits carry no `Co-Authored-By: Claude …`
trailer. The repo's `.claude/settings.json` turns off Claude Code's.

Git's own subjects pass as they are: merge commits, reverts and
`fixup!`/`squash!` commits.

Examples:

```text
feat(core): turn K's contrast about mid-grey (#154)
fix(engine): report a frame's detection once, after the second look (#141)
docs(spec): move signing to the first public release
feat(io)!: write scan files as schema v4 (#139)

BREAKING CHANGE: builds before v4 refuse a scan once this build saves it.
```

The `commit-msg` hook checks the type, the scope, the subject's form and
length, the blank line before the body, and that there's no Claude co-author
line. `git commit --no-verify` skips it, for a commit you will reword before
pushing.

Commits made before 2026-10-20 use plain subjects. They aren't reworded.

## Tests

Before opening a PR, run what your change touches:

```sh
cargo test --workspace
cargo test -p halid-state --features ts --test contract   # the UI's types match the Rust (contract.gen.ts)
cargo clippy --workspace --all-targets -- -D warnings
cargo deny check              # a new dependency: its licence, advisories and source (deny.toml)
cd ui && npm run check        # tokens, typecheck, lint, unit tests
cd ui && npm run knip         # files, exports and dependencies nothing uses
cd ui && npm run e2e          # keyboard tests in Chrome, on the mock backend
```

With [just](docs/building.md#with-just), `just check` runs all of these but
`cargo deny check` and the e2e tests, which are `just deny` and `just e2e`.

The real-app tests and the benchmarks are listed in
[docs/building.md](docs/building.md#tests-and-benchmarks). Never point a test at a folder of
real scans in place: work on a copy, because import writes the scan's state
next to its RAW files.

## Code style

- Write code that reads like the code around it: its naming, its comment
  density, its idioms.
- Lines are long, and the Rust isn't formatted with `cargo fmt` as a whole:
  don't reformat Rust lines you aren't changing.
- The UI is formatted with Prettier (`.prettierrc`, Tailwind's class order
  included): run `npm run format` in `ui/`, and `npm run check` fails on a
  file that isn't. Commits that only reformat go in `.git-blame-ignore-revs`.
- Comments say why. Where the code implements the spec, name the
  requirement (`FR-GEO-03`) or the section (`§8`).

## Licence

Contributions are licensed as the project is, under MIT OR Apache-2.0, as the
[README](README.md#license) says. The RAW decoder, rawler, is LGPL-2.1.
