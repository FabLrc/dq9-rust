# Contributing to DQ9 Rust

DQ9 Rust is a from-scratch Rust reimplementation of *Dragon Quest IX* (Nintendo DS, European
ROM `YDQP01`) for native platforms and the Web. It is **not an emulator**: the game logic is
rewritten from the ARM9 code, and assets are read at run time from the player's own ROM.

Contributions are welcome at every level: bug reports, documentation, tests on synthetic data,
format parsers, tooling, rendering, audio, the application and reverse engineering.

## Quick start

```sh
git clone https://github.com/FabLrc/dq9-rust.git
cd dq9-rust
```

Check the environment, then the fast gate; neither needs a ROM:

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File scripts/doctor.ps1
powershell -ExecutionPolicy Bypass -File scripts/verify.ps1 -Fast
```

```sh
# macOS / Linux
pwsh ./scripts/doctor.ps1
pwsh ./scripts/verify.ps1 -Fast
```

The ROM is optional for the fast gate: put your `YDQP01` dump in `rom/`, or point `DQ9_ROM`
at its absolute path (the test binaries run from each crate's directory, so a relative path
resolves against it) or the application's `--rom <path>`; see "The ROM rule" below. The long
form is in
[`README.md`](README.md): [Quick start](README.md#quick-start), [Setup](README.md#setup) and
[Development](README.md#development).

## The ROM rule

- **No game data in this repository.** Never commit or attach a ROM, a save file, extracted
  assets, textures, models, sounds or long excerpts of game text. A few words or bytes are fine
  when evidence requires them.
- Real-ROM tests need your own European ROM (`YDQP01`). They skip themselves when no ROM is
  found; `scripts/verify.ps1 -RequireRom` fails instead.
- The Web build reads the ROM selected in the page; nothing is uploaded.
- The project is licensed under AGPL-3.0-or-later. By opening a pull request you agree to
  license your contribution under the same terms. There is no CLA and no sign-off requirement.
- Code from other projects: only Unlicense, MIT, 0BSD, Apache-2.0, GPL-3.0-or-later and
  AGPL-3.0 (with notice) can be integrated. The GPL projects and unlicensed sources listed in
  [`docs/external-resources.md`](docs/external-resources.md) are read-only: read them,
  reimplement yourself, never copy or translate.

## How the repository works

| Path | Role |
|---|---|
| `crates/nds-rom` | DS container, Nintendo codecs, NARC, G3D readers. No I/O, builds for wasm. |
| `crates/dq9-formats` | Level-5 formats: archives, tables, text, saves, maps, characters, SDAT. No I/O. |
| `crates/dq9-core` | Deterministic game logic: state, movement, collisions, triggers, scripts, battle. No I/O. |
| `crates/dq9-render` | wgpu renderer close to the DS 3D engine. No I/O. |
| `crates/dq9-audio` | SSEQ sequencer, banks, waves, mixing. No I/O. |
| `crates/dq9-app` | winit + wgpu application, native and Web. The only crate that touches the system. |
| `crates/dq9re` | Reverse-engineering CLI (`cargo dq9re --help`). |
| `re/` | Recovered symbols and the Ghidra scripts; `docs/re/` has one note per format or subsystem. |

Rules that shape every change:

- **Portability**: `nds-rom`, `dq9-formats`, `dq9-core`, `dq9-render` and `dq9-audio` do no I/O
  and compile to wasm. A file, a system clock or an environment variable belongs to `dq9-app`.
- **Determinism**: `dq9-core` advances in fixed steps from explicit inputs. The application
  loop is 60 Hz, the field 30 Hz, like the DS.
- **Untrusted data**: a parser returns an error on corrupt input, never panics.
- **Traceability**: a reimplemented behaviour cites its original function in a comment
  (`ov_017::0218c0f4`, `0x020d91ec`). A fully reimplemented function is listed in a `port:`
  marker (`//! port: 0x020d91ec, ov_017::021ba810`); `cargo dq9re coverage` counts them and CI
  rejects an address that is not a function start in `re/functions.txt`.
- **English everywhere**: docs, identifiers, comments, UI strings and commits.

Where to read before changing something:

- [`docs/architecture.md`](docs/architecture.md) — crates, rules, verification strategy.
- [`docs/status.md`](docs/status.md) — what works today and what is in progress. The maintainer
  rewrites it; do not edit it in a pull request.
- [`docs/roadmap.md`](docs/roadmap.md) — the plan and the open checkboxes.
- [`docs/re/`](docs/re/) — one note per format or subsystem, with evidence and unknowns.
- [`docs/app/`](docs/app/) — running the application, topics, limits.
- [`AGENTS.md`](AGENTS.md) — the rules an AI agent must follow in this repository.

## Set up

You need Rust (via [rustup](https://rustup.rs); `rust-toolchain.toml` pins the version) and
your own European ROM. On Windows the Rust host is `x86_64-pc-windows-gnu` with
[MinGW-w64 (WinLibs)](https://winlibs.com/) in `PATH`. On macOS and Linux the scripts run with
[PowerShell 7](https://learn.microsoft.com/powershell/scripting/install/installing-powershell)
(`pwsh`); CI does the same on Linux. On Debian/Ubuntu install the ALSA headers the audio crate
needs (`sudo apt-get install -y libasound2-dev`, as CI does). Ghidra and melonDS are optional,
and the reverse-engineering tool installer is Windows-only.

```sh
git clone https://github.com/FabLrc/dq9-rust.git
cd dq9-rust
rustup show active-toolchain          # installs the pinned toolchain on first use
rustup target add wasm32-unknown-unknown

# Put the ROM in rom/, at the repository root, or point DQ9_ROM (absolute) / --rom at it.
cargo dq9re info                      # checks the ROM
cargo run -p dq9-app --release -- --new-game
```

Once cloned, check the environment before the first build; the check changes nothing and installs nothing:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/doctor.ps1
```

```sh
pwsh ./scripts/doctor.ps1
```

It checks the pinned toolchain, the wasm target, rustfmt/clippy, the ROM (`YDQP` game code,
optional unless `-RequireRom`) and the optional RE tools, and prints the next command. Add
`-RequireRom` to make a missing or wrong ROM fatal, as the integration gate does.

Without a ROM you can still contribute: format parsers, the CLI, documentation, tooling and
the Web page have tests and checks that need no game data.

### Container or script

Two paths replace the manual installs above; neither carries game data, and the Windows
instructions and CI stay as they are.

- **Dev container** (`.devcontainer/`): Ubuntu 24.04 with the pinned Rust toolchain, the wasm
  target, rustfmt and clippy, PowerShell 7, the ALSA headers, `jq` and Node 22. VS Code and
  Codespaces read `devcontainer.json`; by hand, from the repository root:

  ```sh
  docker build -f .devcontainer/Dockerfile -t dq9-rust-dev .
  docker run --rm -it -v "$PWD:/workspaces/dq9-rust" -w /workspaces/dq9-rust dq9-rust-dev
  pwsh ./scripts/verify.ps1 -Fast
  ```

  Cargo builds into `/home/dev/target` inside the image instead of the mounted tree, because a
  bind mount from Windows or macOS is slow for tens of thousands of small files; the first run
  therefore compiles the workspace, later runs reuse the cache.

- **Setup script** (`scripts/setup-dev.sh`, Linux and macOS): checks every requirement and
  prints the exact install command of `apt-get` or `brew` for each missing one. It installs
  nothing by itself and exits non-zero while a required item is missing; `--apply` runs the
  printed commands and is idempotent:

  ```sh
  bash scripts/setup-dev.sh
  bash scripts/setup-dev.sh --apply
  ```

Neither covers the ROM (yours, never in the image), Ghidra and melonDS (optional; the Windows
installer sets the last two up), nor the browser the Web driver downloads on first use.
`scripts/doctor.ps1` remains the detailed check, inside or outside a container.

## Find something to work on

The [issue tracker](https://github.com/FabLrc/dq9-rust/issues) is the backlog. Useful labels:

- `good first issue` — a self-contained change with a clear acceptance check.
- `help wanted` — a task the maintainer would like someone to take.
- `needs-rom` — needs the European ROM and, usually, melonDS or Ghidra.
- `needs-triage` — not reviewed yet; the maintainer will add the area and milestone.

An issue is **ready** when it states the goal, the expected files or globs, the acceptance
check, and whether a ROM is required. If one of those is missing, ask in the issue before
starting. For anything beyond a small fix, open a Task issue first; it avoids a large pull
request that cannot be merged.

To claim a task, comment that you are taking it and assign yourself if GitHub lets you (the
maintainer can assign you otherwise). **Claim it before the first commit, not when you open the
pull request**: the claim is what stops two people writing the same change, and for a shared file
it reserves the file. One task at a time. If nothing moves for 14 days the maintainer may unassign
it so someone else can pick it up; that is housekeeping, not a judgement.

A one-line typo or a broken link may go straight to a pull request. Anything that changes behaviour,
touches a shared file (below) or spans more than a few lines is claimed first; if an issue is
already assigned to someone else, comment there before starting.

## Workflow

1. Claim the issue (comment and self-assign, see above), then fork the repository and create a
   branch from `main`: `contrib/<issue-number>-<short-slug>`.
2. Commit in small steps, one topic per commit, with a `domain: summary` message
   (`formats: read the map list`, `docs: explain the save slots`). English.
3. Add or update tests. Unit tests use synthetic data; real-ROM tests live in
   `crates/*/tests/real_rom.rs` and skip without a ROM. Never commit a ROM fixture.
4. Run the narrow tests of the crates you touched while working, then the full gate once
   before opening the pull request.
5. Open the pull request against `main` and fill in the template. Reference the issue with
   `Closes #123`.
6. A maintainer reviews. CI must be green. The merge is a squash, so the pull request author
   stays the commit author. Your branch is deleted after the merge.

### Verification

`scripts/verify.ps1` is the single source of verification commands; CI calls it. It runs fmt,
clippy, tests, the wasm build and the coverage block, and stops at the first failure.

```powershell
# Windows
powershell -ExecutionPolicy Bypass -File scripts/verify.ps1 -Fast
powershell -ExecutionPolicy Bypass -File scripts/verify.ps1
powershell -ExecutionPolicy Bypass -File scripts/verify.ps1 -RequireRom
```

```sh
# macOS / Linux
pwsh ./scripts/verify.ps1 -Fast
pwsh ./scripts/verify.ps1
pwsh ./scripts/verify.ps1 -RequireRom
```

- `-Fast` is fmt and clippy only; use it while iterating.
- The default run is the CI gate: fmt, clippy, tests, wasm, coverage.
- `-RequireRom` is the same run and fails if no ROM is found. Use it when your change touches
  game behaviour, formats or parity.
- If your change adds or removes a `port:` marker, run the coverage step and commit the
  regenerated `README.md` progress block; the CI coverage job fails on a stale block. (Internal
  batch workers leave that block to the integration step; external pull requests commit it.)

A visible bug needs a test that asserts the observed state and fails before the fix. A claimed
cause (a route, a height, a transition, a flag) needs an original state or a continuous test
that demonstrates it; otherwise mark it `[hypothesis]` or `[unknown]`.

### Code rules

- Rust edition 2024, `rustfmt` width 100, clippy without warnings (`RUSTFLAGS=-D warnings` in
  CI), no `unsafe`.
- Keep I/O out of the five libraries; wasm must keep building.
- Do not add a second convention next to an existing one. Read the neighbouring module first.
- Do not reformat or rename unrelated code in the same pull request.
- Public APIs: if the change affects another crate or a shared file, say so in the issue.

### Shared files

These files are serialized: only one change at a time. Say in the issue that you are touching them
**when you claim it** (not only in the pull request); repeat the list in the pull request so the
reviewer can check it.

- `crates/dq9-app/src/app.rs` — state struct, constructor and step loop.
- `crates/dq9-app/src/app/input.rs` — key match.
- `crates/dq9-app/src/app/draw.rs::present_frame` — draw order.
- `crates/dq9-app/src/event.rs` and `crates/dq9-app/src/event/**`.
- `crates/dq9-core/src/field.rs`, `crates/dq9-core/src/state.rs`.
- `crates/dq9-core/src/trigger.rs` and `crates/dq9-core/src/trigger/**`.
- `Cargo.toml`, `re/symbols.txt`.

A feature should live in its own module (`app/<module>.rs` plus `app/<module>/**`) so two
features do not queue behind each other.

Do not edit `docs/status.md`, `docs/roadmap.md` or `README.md` in a pull request; the maintainer
owns them. The only exception is the generated progress block between the `coverage` markers.
Put the facts your change adds in `docs/re/<topic>.md` or `docs/app/<topic>.md`, and mention any
status or roadmap update in the pull request description.

## Pull requests

The template asks for:

- what changed and why, with `Closes #<issue>`;
- the exact commands you ran and their result;
- the test that covers a new behaviour or the bug fix;
- evidence for a behaviour change, a screenshot for a UI change;
- the scope: files or globs, and shared files;
- the licence and no-ROM-data checks.

A pull request that is easy to merge is small, has one topic, lists its scope, and includes the
test or evidence. A drive-by reformat, a new dependency without a reason, or a change outside
the announced scope will be sent back.

If GitHub reports a conflict, rebase your branch on `main`; do not merge `main` into it. Avoid
force-pushing after a review unless a maintainer asks for it, because it hides the diff.

## AI-assisted contributions

AI tools are allowed and the project itself uses them. You remain responsible for the result:
every claim needs real evidence, every test must actually pass, and no ROM data may leave your
machine. Point your agent at [`AGENTS.md`](AGENTS.md), which is the repository contract for
agents. If an agent wrote a substantial part of the change, say so in the pull request
description; it helps review and does not disqualify the contribution.

## Communication

- Use issues for design questions and decisions; keep the reasoning public.
- Write in English.
- Be civil. Technical disagreement is welcome; personal attacks, harassment and discrimination
  are not.
- Reviews are best effort. If a pull request has had no answer for a week, a polite ping is
  fine.

Maintainers: the day-to-day runbook (labels, project board, merge and release) is
[`docs/maintainer.md`](docs/maintainer.md).
