# Changelog

What each release changes for someone running sqlshape. A release that
reports or rewrites more than the last is marked, because a pinned version is
moved on purpose: read its entry, run `fix` and `check` on your code, and
update your baseline in the same change.

## Unreleased

## 0.1.2 - 2026-12-29

`check` reports and `fix` rewrites the same as 0.1.1.

### Added

- Each finding names its rule, in brackets after the line number:
  `src/db.rs:4: [one-item-per-line] multiple items on one line; ...`. The
  names are stable, and each is a section of [docs/rules.md](docs/rules.md),
  which shows what the rule reports and what `fix` does about it.

## 0.1.1 - 2026-12-29

Tagged but never published: its build did not finish. Its fix ships in
0.1.2.

**`fix` rewrites more:** literals with a split list after a clause keyword
(see Fixed). `check` reports the same as 0.1.0.

### Fixed

- `fix` indents the items it splits off a line opened by a clause keyword
  under that keyword. `FROM a x, b y` became `FROM a x,` and a second line
  `b y` flush with `FROM`; the second line is now indented 4 spaces.

## 0.1.0 - 2026-12-29

The first release: `check` and `fix` for SQL in Rust and TypeScript string
literals, with a per-file baseline for adopting it on a codebase that already
has findings. What each command does is in
[docs/what_it_formats.md](docs/what_it_formats.md).
