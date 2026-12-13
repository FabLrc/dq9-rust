# Maintainer runbook

One page for running the project with outside contributors. It does not replace
[`status.md`](status.md): the status is a snapshot of the port, this file is the process.

## Model

- **Issue** = one unit of work someone can claim: goal, scope, acceptance check, ROM need.
- **Project board** = the view of who is doing what. It is a view over issues and pull
  requests, not a second backlog.
- **Pull request** = the delivery. CI and the template make the state verifiable.
- **`docs/status.md`** = the maintainer's snapshot after integration, never a changelog.
- **Releases** = the public credit and the user-visible summary.

One source per question: "what is left?" → issues and milestones; "who is on what?" → project
board; "what works?" → status; "what shipped?" → releases.

## One-time setup

### Labels

The defaults (`bug`, `documentation`, `enhancement`, `good first issue`, `help wanted`,
`question`) stay. Add one area label per crate, plus the workflow labels:

| Label | Colour | Use |
|---|---|---|
| `area:formats` | `1d76db` | `nds-rom`, `dq9-formats` |
| `area:core` | `0e8a16` | `dq9-core` |
| `area:render` | `5319e7` | `dq9-render` |
| `area:audio` | `fbca04` | `dq9-audio` |
| `area:app` | `c2e0c6` | `dq9-app`, Web |
| `area:re` | `d93f0b` | `re/`, `docs/re/`, Ghidra, melonDS |
| `area:docs` | `0075ca` | documentation and guides |
| `area:ci` | `bfd4f2` | scripts, CI, tooling |
| `needs-rom` | `b60205` | requires the European ROM to verify |
| `needs-triage` | `fbca04` | not reviewed yet |
| `breaking` | `000000` | release-note category |
| `skip-changelog` | `ededed` | excluded from generated notes |

```bash
gh label create "area:formats" --color 1d76db --description "nds-rom / dq9-formats"
gh label create "area:core" --color 0e8a16 --description "dq9-core"
gh label create "area:render" --color 5319e7 --description "dq9-render"
gh label create "area:audio" --color fbca04 --description "dq9-audio"
gh label create "area:app" --color c2e0c6 --description "dq9-app and Web"
gh label create "area:re" --color d93f0b --description "reverse engineering"
gh label create "area:docs" --color 0075ca --description "documentation"
gh label create "area:ci" --color bfd4f2 --description "scripts, CI, tooling"
gh label create "needs-rom" --color b60205 --description "needs the European ROM to verify"
gh label create "needs-triage" --color fbca04 --description "not reviewed yet"
gh label create "breaking" --color 000000 --description "breaking change"
gh label create "skip-changelog" --color ededed --description "excluded from release notes"
```

Run once; an existing label is left alone.

### Milestones

One milestone per user-visible goal, mapped to a roadmap section:

```bash
gh api repos/FabLrc/dq9-rust/milestones \
  -f title="v0.4" -f description="Next playable slice; roadmap J5"
```

Keep at most two open milestones. An issue without a milestone is backlog, not a commitment.

### Project board

The board is [DQ9 Rust](https://github.com/users/FabLrc/projects/2): public, with
`FabLrc/dq9-rust` as its default repository and the eight seed issues in Todo. It starts with
the **Board** view and the native Status field. Add the fields and views below as the project
grows.

- **Status**: Todo, In Progress, Done (add In review if the board needs a review column).
- **Area**: single select, the eight labels above.
- **ROM**: single select, Yes / No.
- **Size**: single select, Small / Medium / Large.

Views:

- **Board** (exists): group by Status.
- **Who is on what** (add): group by Assignee, filter `is:open`.
- **By area** (add): group by Area, filter `is:open`.
- **Done** (add): filter `is:closed`, sort by updated.

Built-in workflows: auto-add issues and pull requests, item closed → Done, pull request merged
→ Done. No custom action is needed.

### Ruleset for `main`

Settings → Rules → Rulesets → New branch ruleset:

- target `main`;
- bypass list: repository admin, so the local `scripts/integrate.ps1` flow still pushes;
- require a pull request before merging (0 approvals: a solo maintainer cannot approve their
  own pull request);
- require the status checks `lint`, `test`, `wasm`, `coverage`, `deny`
  (`deny`: the `deny.toml` licence allowlist and the RustSec advisories, no ROM needed);
  `test-macos` runs on every pull request but is **not required yet**: add it once it has
  been green on `main` for a full cycle, so a first macOS-only breakage cannot block every
  merge;
- `docs` (every pull request, no ROM, no Rust build) runs `scripts/check-docs.ps1`: relative
  links and anchors in `docs/**`, `README.md`, `CONTRIBUTING.md` and `AGENTS.md`, then
  spelling with the pinned `typos` and `typos.toml`. Its baseline exceptions are the
  `typos.toml` entries (each with a reason) and the link baseline of the script (the
  git-ignored `tools/` checkouts). It is **not required yet** either: add it once it has been
  green on `main` for a full cycle.
- require conversation resolution;
- block force pushes; restrict deletions;
- optional: require linear history (squash merges keep it linear).

Repository settings → General → Pull requests:

- allow **squash merging** only; uncheck merge commits and rebase;
- automatically delete head branches.

Actions → General → Fork pull request workflows: keep "require approval for first-time
contributors".

CI runs on every pull request, including documentation-only ones. Do not add a `paths-ignore`
filter to `pull_request`: a required check that is skipped stays pending and blocks the merge.

### Seed the backlog

The first eight issues are seeded (#1–#8). Use this table as a pattern for the next ones; the
template supplies the fields.

| Title | Area | ROM | Entry point |
|---|---|---|---|
| `docs: verify the quick start on Linux and macOS` | docs | no | Run the README commands on a clean machine with `pwsh`; fix what does not match. |
| `web: keyboard and screen-reader pass on the ROM picker` | app | no | `crates/dq9-app/web/index.html`: labels, focus order, status announcements. |
| `dq9re: reject a ROM with the wrong game code` | formats | no | Compare the header `game_code` with `YDQP`; name the expected European ROM. Synthetic header tests. |
| `docs: index the [unknown] and [hypothesis] markers` | docs | no | Inventory them by note; leave the fact-checking part to a `needs-rom` follow-up. |
| `re: classify the next ARM9 NitroSDK routines` | re | yes | Method in [`re/nitro-sdk.md`](re/nitro-sdk.md); no attribution by prefix. |
| `core: model the next shop beyond Angel Falls` | core | yes | Roadmap J5; needs a parity reference or a real save. |
| `app: companions on the battle scene` | app | yes | Open item in status; formation and models. |
| `re: establish script native 554` | re | yes | It writes the message window's `+0x99c`; find the reader and the effect. |

Check for an existing issue first; the template supplies the fields.

## Triage

For each new issue:

1. Add one `area:*`, `needs-rom` when applicable, `good first issue` when appropriate.
2. Add a milestone if it is committed work.
3. Check the definition of ready: goal, expected scope, acceptance command, ROM need. Ask in
   the issue if one is missing; do not assign a vague task.
4. Close duplicates and out-of-scope requests with a one-line reason.
5. Remove `needs-triage` when done.

## Claim and assignment

- A contributor comments and self-assigns; assign them if GitHub does not let them. The claim is
  made **before** the first commit, not when the pull request opens: it is the reservation.
- One issue per person. A second issue waits until the first is merged or released.
- 14 days without a commit, comment or question: ask once, then unassign and keep the issue.
- Shared files (listed in [`CONTRIBUTING.md`](../CONTRIBUTING.md)) are serialized: only one
  claimed issue at a time may name them, and the issue names them at claim time.
- A small drive-by (typo, broken link) may arrive as a pull request without a claim; anything
  larger is sent back to an issue first.

## Review and merge

Checklist:

- CI green, including `coverage` and `docs` (links, anchors, spelling).
- The issue was claimed before the work (or the change is a small drive-by); a shared file was
  named in the issue.
- Scope matches the issue; no `rom/`, `build/`, `tools/`, `*.nds` or `*.sav`.
- A test for new behaviour; a bug fix has a test that failed before.
- Evidence for a behaviour change; a screenshot for a UI change.
- `port:` markers cite function starts; the README progress block is regenerated.
- Docs updated in `docs/re/` or `docs/app/`; no `status.md`, `roadmap.md` or `README.md` edits
  (except the progress block).
- No GPL or unlicensed code copied; MIT/Unlicense/0BSD/Apache attribution present.

For a ROM-sensitive change, either the contributor provides the test name and its output, or
check out the pull request and run the gate locally:

```bash
gh pr checkout 123
pwsh ./scripts/verify.ps1 -RequireRom
git switch main
```

Merge:

```bash
gh pr merge 123 --squash --delete-branch --subject "domain: summary"
```

Do **not** use `scripts/integrate.ps1` for an external pull request: its squash commit is
authored by the maintainer, which loses the contributor's attribution. Keep it for the internal
batch branches, where the maintainer is the author anyway.

After the merge: the issue closes through `Closes #N`; labels feed the next release notes; do
not rewrite `status.md` for a single pull request, do it at the end of a wave or a milestone.

## Who advanced on what

Three native views, no custom tooling:

1. Project board **Who is on what**: grouped by Assignee, filter `is:open`.
2. Merged pull requests:

   ```bash
   gh pr list --state merged --limit 30 \
     --json number,title,author,mergedAt,labels \
     --jq '.[] | "\(.mergedAt[0:10])  @\(.author.login)  #\(.number)  \(.title)"'
   ```

3. Commit authors (a squash merge keeps the pull request author):

   ```bash
   git shortlog -sne --since="1 month ago"
   ```

GitHub → Insights → Contributors gives the same picture over the whole history. Direct commits
from the internal batch workflow have no pull request; they are the maintainer's. A release note
can add a short "Batches" paragraph from `status.md` for them.

## Releases

At a milestone:

```bash
gh release create v0.4 --generate-notes --title "v0.4"
```

[`.github/release.yml`](../.github/release.yml) groups the generated notes by label. Generated
notes only include pull requests; add a short paragraph for the internal batches and the
milestone result from `status.md`. Tag the integration commit on `main`.

## Weekly loop (15 minutes)

1. Triage new issues (5 min).
2. Board: unblock, unassign stale claims, move cards.
3. Pull request queue: review what is green, ask for the missing test or evidence.
4. If the ready backlog is empty, seed one good-first issue.
5. Rewrite `status.md` only if a wave or a milestone ended.

Monthly: release notes, roadmap checkboxes, `scripts/prune-branches.ps1` then `-Apply`,
`scripts/prune-build.ps1`, and a look at labels that are never used.

## Guardrails

- No CLA, no DCO: AGPL-3.0-or-later is the inbound and outbound licence.
- No `TASKS.md` and no wiki: issues are the backlog, docs are versioned. A second list goes
  stale and conflicts.
- Do not mirror the internal AI batches as issues. The public backlog is for work someone can
  claim; the batch specs stay in `build/batches/` (ignored by git).
- Do not turn `status.md` into a changelog. It is a snapshot, rewritten.
- Do not require a check that a path filter can skip. If you add a CI job, make sure it runs
  on every pull request; a job on probation (today `test-macos` and `docs`) stays out of the
  required list until it has been green on `main` for a full cycle, then it joins the ruleset.
- Do not accept a ROM, a save or extracted data, even as a "small" test fixture.
