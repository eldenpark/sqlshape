# Embedded SQL

When SQL is embedded in Rust, TypeScript or Python, format it as if it lived in
its own `.sql` file, and don't let it inherit the surrounding code's
indentation. The SQL is then easy to read, to copy into a database console, and
to diff, and a formatter can own its layout.

The rules are written in Rust terms. **They apply unchanged to TypeScript and
Python**; only the literal and the bind syntax differ, and
[§ TypeScript](#typescript) and [§ Python](#python) say how.

## Rules

- **Use an `r##"..."##` raw string**, so quoting inside the SQL (a `'string'`,
  a `"quoted identifier"`) never collides with the delimiter and never needs an
  escape.
- **Put the opening `r##"` and the closing `"##` on lines of their own.** The
  closing delimiter sits flush-left, in column 0.
- **Write the SQL flush-left.** Top-level clauses (`SELECT`, `FROM`, `WHERE`,
  `INSERT`, `UPDATE`, `SET`, `VALUES`, `RETURNING`, ...) start in column 0, not
  indented to line up with the code around them.
- **Indent continuations by 4 spaces:** `AND` and `OR` under `WHERE`,
  assignments under `SET`, the body of an `EXISTS (...)`.
- **One item per line** for the lists a reader scans: `SELECT` and `RETURNING`
  projections, `SET` assignments, an `INSERT`'s column list and a `VALUES` row.
  Each item is indented 4 spaces under its keyword, with the comma trailing.
  - A single item may stay on the keyword's line: `SELECT count(*)`,
    `RETURNING id`.
  - An `INSERT`'s column list and a `VALUES` row open after their `(` and close
    with `)` on a line of their own.
  - In a `VALUES` with several rows, the row is the item: one row per line,
    its values together, so an inline table still reads as a table.
  - Lists read as one thing may stay on one line: a function's arguments, an
    `IN (...)` list, a conflict target, a window's `PARTITION BY`, and
    `ORDER BY` and `GROUP BY`.
- **Break a query across lines** instead of cramming it onto one, and expand
  subqueries the same way.
- **Keep each query self-contained.** Write the SQL out in full, columns
  included. Don't hoist column lists or clause fragments into shared constants
  or build them with `format!`: prefer a hardcoded query, and accept the
  duplication. Keep runtime string building for SQL that is genuinely dynamic
  in a way a bind can't express, such as an optional `LIMIT` or a conditional
  clause.
- **Always pass values as bind parameters** (`$1`, `$2`, ...). Never
  interpolate a value into the SQL text.

## Examples

A write, with the column list and the row one item per line:

```rust
sqlx::query(
    r##"
INSERT INTO members (
    group_id,
    user_id,
    role
)
VALUES (
    $1,
    $2,
    $3
)
ON CONFLICT (group_id, user_id) DO NOTHING
"##,
)
.bind(group_id)
.bind(user_id)
.bind("member")
.execute(pool)
.await?;
```

A read, with a one-per-line projection, an indented `AND`, and an expanded
subquery:

```rust
sqlx::query_as::<_, GroupRow>(
    r##"
SELECT
    g.id,
    g.name,
    o.name AS owner_name,
    EXISTS (
        SELECT 1
        FROM members m
        WHERE m.group_id = g.id
            AND m.removed_at IS NULL
    ) AS has_members
FROM groups g
JOIN users o ON o.id = g.owner_id
WHERE g.archived_at IS NULL
    AND g.organization_id = $1
ORDER BY lower(g.name), g.id
"##,
)
```

Several rows, one per line:

```rust
sqlx::query(
    r##"
INSERT INTO roles (
    code,
    label
)
VALUES
    ('owner', 'Owner'),
    ('member', 'Member'),
    ('guest', 'Guest')
"##,
)
```

## Typed columns come back typed

Read a table's columns as columns, into a struct (`sqlx::FromRow`,
`query_as`), not packed into JSON with `jsonb_build_object` and unpacked in
code. JSON turns dates into strings and drops numeric types, and the driver can
no longer check a name or a type inside it, so a typo becomes a missing key at
run time instead of a compile error.

`jsonb_build_object` is the right tool for what is JSON anyway: a nested result
built in one query (usually inside `jsonb_agg`), a value bound for a `jsonb`
column (an outbox row, an audit payload), and test fixtures.

## A list that mirrors the schema needs a check

The duplication accepted above is a query's own text: each query names what it
reads. It does not stretch to a **list that copies a set owned somewhere
else**, such as the columns a trigger or function writes, or every column with
a given prefix, kept by hand in another file. Nothing ties the copies together,
so a column added to the owner and missed in the copy is not an error: the copy
just stops covering it, and whatever it guards passes.

Pick one of these instead, in order of preference:

1. **Ask the owner.** Have the code that writes the set say what it wrote or
   changed (`RETURNING`, or a function that returns the changed columns), so
   there is no second list.
2. **Derive it.** When the set follows a naming rule, read it by that rule:
   `to_jsonb(row)` filtered on the prefix, or `information_schema.columns`.
3. **Keep one list and test it.** One constant that builds the SQL, and a
   database test comparing it with `information_schema.columns`, so a
   forgotten column fails CI instead of passing silently.

## TypeScript

Everything above holds. A **backtick template literal** stands in for
`r##"..."##`, for the same reason: SQL's own quotes need no escaping inside it.

```ts
await pool.query(
  `
INSERT INTO jobs (
    name,
    description
)
VALUES (
    $1,
    $2
)
ON CONFLICT (name) DO NOTHING
`,
  [name, description],
);
```

- **Transaction control is not a query.** `client.query("BEGIN")`, `"COMMIT"`
  and `"ROLLBACK"` stay as they are, a plain string on one line. The rule to
  reason by: if it would not look out of place in a `.sql` file, format it; if
  it is a one-word command, leave it.
- **Don't interpolate a value.** `${...}` in a SQL template is the TypeScript
  form of the `format!` warning above: pass values as `$n` binds. An
  _identifier_ sometimes has to be interpolated, because a table or column
  name cannot be a bind parameter. Do it from compile-time constants only, and
  say so in a comment where you do.
- **An interpolation is one opaque item.** sqlshape judges the SQL around a
  `${...}` and never looks inside it: `SELECT ${expr} AS x, a, b` is flagged
  for `a, b`, and fix splits the visible commas without touching the code in
  the interpolation. What an interpolation produces at run time is not in the
  literal, so `INSERT INTO t (${cols})` passes whatever `cols` holds; a column
  list kept in a variable is one nothing checks.

## Python

Everything above holds. A triple-quoted `"""\` literal stands in for
`r##"..."##` (the backslash keeps the SQL's first line from starting with a
newline), and the SQL is flush-left inside a function too.

```python
cur.execute(
    """\
SELECT
    g.id,
    g.name
FROM groups g
WHERE g.organization_id = %(organization_id)s
    AND g.archived_at IS NULL
""",
    {"organization_id": organization_id},
)
```

- **Binds are the driver's.** psycopg takes `%(name)s` (or `%s`), sqlite3
  `:name` (or `?`), asyncpg `$1`. Prefer named binds where the driver has
  them. With psycopg's binds, a literal `%` in the SQL is written `%%`.
- **Never fill a value in with an f-string, `str.format` or
  `string.Template`.** An identifier that cannot be a bind is built with
  `psycopg.sql` (`sql.Identifier`), or from constants only, said in a comment.
- **sqlshape does not read Python yet.** The convention holds there by review
  alone.
