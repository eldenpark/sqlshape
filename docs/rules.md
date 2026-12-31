# Rules

What each `check` finding means, and what `fix` does about it. A finding names
its rule in brackets, and the rule's name is its heading here:

```
src/db.rs:4: [one-item-per-line] multiple items on one line; use one column/value per line
```

A finding is reported at the line its literal opens on, or for a list, at the
line of the list. The examples are Rust; in TypeScript the literal is a
`` `...` `` template and the delimiters in the messages are `` ` ``. Why the
convention asks for each of these is in
[conventions/embedded_sql.md](conventions/embedded_sql.md).

`check` does not judge indentation, keyword case or line length.

| Rule | Reports |
| --- | --- |
| [raw-literal](#raw-literal) | SQL in a literal that would need escaping |
| [one-line](#one-line) | a whole statement on one line |
| [opener-line](#opener-line) | SQL on the opening delimiter's line |
| [closer-line](#closer-line) | SQL on the closing delimiter's line, or that delimiter indented |
| [one-item-per-line](#one-item-per-line) | two items of a list on one line |
| [keyword-alone](#keyword-alone) | `SELECT`, `RETURNING` or `SET` holding the first of several items |
| [one-condition-per-line](#one-condition-per-line) | two conditions of a `WHERE`, `HAVING` or `ON` on one line |

## raw-literal

A Rust literal is a normal string, or a raw string with other than two `#`; a
TypeScript literal is in single or double quotes. In a literal that never
needs escaping, a `'string'` or a `"quoted identifier"` in the SQL is written
as it would be in a `.sql` file.

Reported:

```rust
sqlx::query("
SELECT id
FROM app.users
WHERE email = $1
")
```

`fix` writes:

```rust
sqlx::query(r##"
SELECT id
FROM app.users
WHERE email = $1
"##)
```

`fix` leaves a literal with real escapes (`\n`, `\"`, `\t`) for a person,
because a raw string or a template cannot hold them, and says so. A Rust
`\` line continuation is not an escape and is dropped.

## one-line

The whole statement is on one line.

Reported:

```rust
sqlx::query(r##"SELECT id FROM app.users WHERE email = $1"##)
```

`fix` writes:

```rust
sqlx::query(r##"
SELECT id
FROM app.users
WHERE email = $1
"##)
```

`fix` breaks the statement before each clause keyword (`FROM`, `WHERE`, each
`JOIN`, `GROUP BY`, `ORDER BY`, `RETURNING` and the rest), indents `AND` and
`OR` under the condition they continue, and splits the lists the
[one-item-per-line](#one-item-per-line) rule judges. Nothing inside
parentheses or quotes is taken for a clause.

## opener-line

The SQL starts on the opening delimiter's line instead of the next.

Reported:

```rust
sqlx::query(r##"SELECT id
FROM app.users
WHERE email = $1
"##)
```

`fix` moves the SQL to the next line, as in [one-line](#one-line)'s result.

## closer-line

The SQL ends on the closing delimiter's line, or the closing delimiter is
indented. Flush-left, the delimiter does not change what the last line of the
SQL holds.

Reported:

```rust
sqlx::query(r##"
SELECT id
FROM app.users
WHERE email = $1"##)
```

`fix` puts the delimiter on a line of its own, flush-left, as in
[one-line](#one-line)'s result.

## one-item-per-line

A line holds two or more items of a list the convention puts one per line:
a projection, `SET` assignments, an `INSERT`'s column list and a single
`VALUES` row. A multi-row `VALUES` is judged by row, so an inline table keeps
each row on one line. At most one finding per line.

Reported:

```rust
sqlx::query(r##"
UPDATE app.users
SET
    name = $1, email = $2
WHERE id = $3
"##)
```

`fix` writes:

```rust
sqlx::query(r##"
UPDATE app.users
SET
    name = $1,
    email = $2
WHERE id = $3
"##)
```

Lists read as one thing are never reported: a function's arguments, an
`IN (...)` list, a conflict target, a window, an array, a subquery kept on
one line, and `ORDER BY` and `GROUP BY`.

A query in parentheses written over several lines (a CTE's body, an
`EXISTS`, an `IN` or a `FROM` subquery) is judged like a statement: its
projection one item per line, its `SELECT` alone, its conditions one per
line. `fix` opens one whose SQL starts on the `(` line, putting the SQL on
the lines below, indented 4, and the `)` on a line of its own. A trailing comma, or a comma
followed only by a comment, does not start a second item. `fix` opens an
`INSERT`'s column list and a `VALUES` row after their `(`, one item per line
indented 4, and closes them with `)` on a line of its own. It does the same to
one already split beside its `(`, `(a,` then `b)`, which `check` accepts.

## keyword-alone

`SELECT`, `SELECT DISTINCT`, `RETURNING` or `SET` holds the first of several
items, so the items below it do not line up with the first. The message names the
keyword as written. A single item may stay on the keyword's line:
`SELECT count(*)`, `RETURNING id`.

Reported:

```rust
sqlx::query(r##"
SELECT id, email
FROM app.users
"##)
```

`fix` writes:

```rust
sqlx::query(r##"
SELECT
    id,
    email
FROM app.users
"##)
```

`SET` is held to the same rule, so `SET a = 1,` with the other assignments
below is reported, and `fix` puts `SET` alone. `VALUES` is treated the same
way by `fix`, which puts the keyword alone when a second row shares its line;
`check` reports that case as [one-item-per-line](#one-item-per-line).

`SELECT DISTINCT ON (…)` is one keyword with its key list, which is not an
item: the items are what follows the list's closing parenthesis, and `fix`
leaves the list on the `SELECT DISTINCT` line with the items below it. An
`ON (…)` put on the line below a bare `SELECT DISTINCT` is reported, and `fix`
joins it to the keyword's line again.

## one-condition-per-line

A `WHERE`, `HAVING` or join `ON` puts a second condition on the line of the
one before: an `AND` or `OR` outside parentheses that does not start its
line. At most one finding per line. A one-line statement is reported as
[one-line](#one-line) instead.

Reported:

```rust
sqlx::query(r##"
SELECT id
FROM app.users
WHERE team_id = $1 AND deleted_at IS NULL
"##)
```

`fix` writes:

```rust
sqlx::query(r##"
SELECT id
FROM app.users
WHERE team_id = $1
    AND deleted_at IS NULL
"##)
```

The new line is indented 4 under the clause that opened the condition, in a
subquery as at the top. Never split: conditions inside parentheses, which
are one condition (`(a OR b)`), the `AND` of a `BETWEEN`, anything inside
`CASE ... END`, and an `AND` or `OR` outside a condition, as in
`SELECT a AND b AS both`.
