## What

<!-- One paragraph. What changes, and what is now true? -->

## Why

Closes #

<!-- Link the issue. For a small fix without an issue, say why it is small. -->

## Area

- [ ] formats / nds-rom
- [ ] core
- [ ] render
- [ ] audio
- [ ] app / Web
- [ ] reverse engineering
- [ ] docs / tooling / CI

## Verification

Commands run, with their result:

```text
...
```

- [ ] `scripts/verify.ps1` passes locally (`-RequireRom` when the change needs the ROM).
- [ ] New behaviour is covered by a test; a bug fix has a test that failed before.
- [ ] `port:` markers, if any, cite function starts in `re/functions.txt`, and the README
      progress block is regenerated.
- [ ] Docs updated: `docs/re/<topic>.md` for a format or behaviour, `docs/app/` for a UI change.
- [ ] No ROM, save, extracted asset or long game-text excerpt.
- [ ] Shared files were announced in the issue (`app.rs`, `input.rs`, `draw.rs::present_frame`,
      `event/**`, `field.rs`, `state.rs`, `trigger/**`, `Cargo.toml`, `re/symbols.txt`).
- [ ] No unrelated reformatting or drive-by changes.

## Evidence

<!-- Behaviour change: paths under build/evidence/<name>/ and the first 12 characters of the
     sha256. UI change: a screenshot. Delete this section if neither applies. -->

## Notes for review

<!-- Limits, hypotheses, follow-ups, decisions the reviewer should check. -->
