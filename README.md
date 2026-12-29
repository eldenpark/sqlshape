# sqlshape

Check and format the SQL inside your Rust and TypeScript string literals, so it
reads as if it lived in its own `.sql` file: one clause per line, one item per
line, flush-left, in a literal that never needs escaping.

SQL formatters read `.sql` files. Most application SQL is not in one: it is a
string literal, written on one line because that was quickest, escaped where
it had to be, and left that way because nothing reads it. sqlshape is for that
SQL. Only whitespace and the literal's delimiters ever change: quoted text,
comments and every token of the SQL come through as they were.

## Examples

Every example is sqlshape's real output.

### A query that grew on one line

```rust
let rows = sqlx::query_as!(Member, "SELECT id, name, role FROM app.members WHERE team_id = $1 AND role <> 'guest' ORDER BY name", team)
```

`sqlshape fix --write` writes (rustfmt may then lay out the call around it):

```rust
let rows = sqlx::query_as!(Member, r##"
SELECT
    id,
    name,
    role
FROM app.members
WHERE team_id = $1
    AND role <> 'guest'
ORDER BY name
"##, team)
```

A clause per line and an item per line make the next diff one line: adding a
column, or a condition, touches nothing else. The raw string means the SQL
never needs escaping, and flush-left means it reads as it would in its own
file.

### An insert whose columns and values must line up

```rust
sqlx::query("INSERT INTO app.audit (actor, action, detail) VALUES ($1, $2, $3)")
```

```rust
sqlx::query(r##"
INSERT INTO app.audit (
    actor,
    action,
    detail
)
VALUES (
    $1,
    $2,
    $3
)
"##)
```

One column and one value per line, so the third column and the third value
are on the same line of each list, and a column added to one list without the
other stands out in review.

### Quoted text that looks like syntax

```rust
sqlx::query("UPDATE app.users SET name = $1, note = 'it''s fine -- really' WHERE id = $2")
```

```rust
sqlx::query(r##"
UPDATE app.users
SET
    name = $1,
    note = 'it''s fine -- really'
WHERE id = $2
"##)
```

The `--` and the doubled quote are inside a string, so they are left alone: a
formatter that took `--` for a comment would have hidden the rest of the
statement. sqlshape never changes quoted text or comments, and checks that it
did not on every literal it rewrites
([the promises](docs/what_it_formats.md#the-promises)).

### TypeScript, interpolations included

```ts
const { rows } = await client.query(`SELECT s.id, s.started_at, u.name FROM app.sessions s JOIN app.users u ON u.id = s.user_id WHERE s.team_id = ${team} AND s.started_at > $1`, [since]);
```

```ts
const { rows } = await client.query(`
SELECT
    s.id,
    s.started_at,
    u.name
FROM app.sessions s
JOIN app.users u ON u.id = s.user_id
WHERE s.team_id = ${team}
    AND s.started_at > $1
`, [since]);
```

The `${team}` is kept as written and treated as one token, so the SQL around
it is laid out like any other.

## Install

Prebuilt binaries for Linux, macOS and Windows are on the
[releases page](https://github.com/eldenpark/sqlshape/releases), each with a
SHA-256 checksum. To install the latest:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/eldenpark/sqlshape/releases/latest/download/sqlshape-installer.sh | sh
```

or build a release from source with
`cargo install --locked --git https://github.com/eldenpark/sqlshape --tag <tag>`,
where `<tag>` is a release's, such as `v0.1.0`.

In CI, pin a version and its checksum: a new version may report or rewrite
more than the last, so upgrading is a change of its own. A ready step is in
[docs/ci.md](docs/ci.md).

## Getting started

```sh
sqlshape check              # report literals that break the convention
sqlshape fix                # show, as a diff, what fix would change
sqlshape fix --write        # change the files
```

Paths default to `.`. Directories are walked honouring `.gitignore`, skipping
hidden entries, `target` and `node_modules`. `check` exits 1 when it finds
something.

A codebase with hundreds of findings already need not fix them all in one
large diff: record each file's count with
`sqlshape check --baseline sqlshape-baseline.txt --write-baseline`, then run
`sqlshape check --baseline sqlshape-baseline.txt` in CI. A file fails only when
it gains findings, so files get fixed as people touch them; rewrite the
baseline when one comes down.

## Compared with other SQL formatters

They do a different job. A SQL formatter owns a whole statement in a `.sql`
file; sqlshape enforces one layout convention on SQL that lives inside another
language, and changes nothing else.

| | sqlshape | SQL formatters (sqlfluff, sqruff, pgFormatter, sqlfmt, sql-formatter) |
| --- | --- | --- |
| Reads | string literals in `.rs` and `.ts` files | `.sql` files, or SQL text passed in |
| Changes | whitespace and the literal's delimiters, only where a rule is broken | the statement's whole layout, to the formatter's style; some also rewrite keywords' case, aliases or quoting |
| Knows SQL | as clauses, lists, quotes and comments; no dialect grammar | a full grammar per dialect, so far more rules: naming, ambiguous joins, unused aliases |
| Unparseable SQL | laid out by the same rules, since nothing is parsed | usually skipped or reported as an error |
| Adopting it on an existing codebase | a per-file baseline | per-rule configuration and ignore comments |

**Formatting SQL inside a host language.** In JavaScript and TypeScript,
Prettier plugins can format SQL in tagged templates (`` sql`...` ``), through
sql-formatter: a full formatter's layout, applied where the tag marks it. We
know of no tool that does this for Rust's `sqlx` calls, or for SQL passed to a
plain `.query(...)` call in TypeScript, which is what sqlshape reads.

**Running a full formatter over extracted literals.** Before writing sqlshape,
we extracted 35,000 literals from a real codebase and ran sqruff's formatter
over them. It parsed all of them, but it reformatted about 60% to its own
style, two of its rewrites changed what a query meant, a second run changed
some results again, and it took two orders of magnitude longer than sqlshape
does on the same files. None of that is a flaw for its own job; it is the
cost of applying a whole-statement formatter where the goal was one
convention and a guarantee that nothing but whitespace moves.

**When to use which.** Use a SQL formatter or linter for `.sql` files:
migrations, dbt models, reports. Use sqlshape for the SQL in your application
code. They do not conflict; a project can run both.

## Documentation

- [docs/](docs/README.md): what sqlshape formats, the convention it enforces,
  running it in CI and releasing it.
- [CHANGELOG.md](CHANGELOG.md): what each release changes.

## License

MIT or Apache-2.0, at your option.
