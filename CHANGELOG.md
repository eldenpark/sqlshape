# Changelog

What each release changes for someone running sqlshape. A release that
reports or rewrites more than the last is marked, because a pinned version is
moved on purpose: read its entry, run `fix` and `check` on your code, and
update your baseline in the same change.

## Unreleased

## 0.1.6 - 2026-12-30

**Reports and rewrites more than 0.1.5.** Run `fix` and `check` over your
code in the change that moves to it.

### Fixed

- `fix` no longer splits `SELECT DISTINCT ON (…)` as though its key list were
  the first item, which wrote `SELECT DISTINCT` alone and `ON (…)` at the head
  of the item lines. The key list stays on the keyword's line and the items go
  below it. A line that runs `ON(` with no space is read the same way.
- A subcommand's `--help` or `-h` prints the help. `fix --help` used to run
  `fix` over the current directory.

### Changed

- `check` reports a bare `SELECT DISTINCT` with `ON (…)` on the line below it
  (keyword-alone), as an earlier `fix` wrote it, and `fix` joins the two lines
  again.
- A flag the command does not take is a usage error (exit 2). It used to be
  ignored, so a misspelled `--write` ran a dry run.

## 0.1.5 - 2026-12-30

**Rewrites more than 0.1.4; reports the same.** Run `fix` over your code in
the change that moves to it.

### Changed

- `fix` opens an `INSERT`'s column list or a `VALUES` row whose first item
  ends beside its `(` and whose other items follow on lines below:
  `(a,` then `b)` becomes the list opened after the `(`, one item per line
  indented 4, and `)` on a line of its own. `check` still accepts the old
  layout, since it does not judge indentation. A row that runs onto a second
  line only inside a call, `(coalesce($1,` then `$2))`, is left as it is.

## 0.1.4 - 2026-12-30

**Reports and rewrites more than 0.1.3.** Run `fix` over your code and
rewrite your baseline in the same change.

### Added

- A Rust `format!` template that holds a statement is SQL: checked and fixed
  like a `const`, each `{...}` slot one item that comes back byte for byte.
  Only a template whose statement and clause keywords are in capitals counts,
  so a message that mentions selecting from something is left alone.

## 0.1.3 - 2026-12-29

**Reports and rewrites more than 0.1.2.** Run `fix` over your code and
rewrite your baseline in the same change.

### Added

- [one-condition-per-line](docs/rules.md#one-condition-per-line): in a
  `WHERE`, `HAVING` or join `ON`, an `AND` or `OR` outside parentheses that
  shares a line with the condition before it. `fix` starts each on its own
  line, indented 4 under the clause.

### Changed

- A query in parentheses written over several lines, such as a CTE's body or
  an `EXISTS`, is held to the same rules as a statement: one item per line,
  its `SELECT` alone, one condition per line. One kept on a single line is
  still one item.
- [keyword-alone](docs/rules.md#keyword-alone) covers `SET`: `SET a = 1,`
  with the other assignments below is reported, and `fix` puts `SET` alone.
- `fix` runs its pass until nothing changes, so a subquery it opens is laid
  out in the same run.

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
