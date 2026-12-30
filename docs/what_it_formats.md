# What sqlshape formats

Which literals sqlshape treats as SQL, what `check` reports about them, what
`fix` writes, and what it promises never to change. The convention behind the
rules, with examples, is [conventions/embedded_sql.md](conventions/embedded_sql.md).
The exact behaviour, case by case, is in the tests under `src/tests/`, one file
per subject, written to be read as the specification.

## Files

`.rs` files are read as Rust and `.ts` files as TypeScript. Other files
(`.tsx` included, for now) are not read.

## Which literals are SQL

sqlshape judges only a string literal that is plainly SQL. Everything else in
a file is left alone, even a string that happens to contain SQL.

**In Rust:**

- **The first argument of a query function:** `query`, `query_as`,
  `query_scalar`, and their `_with` forms, with or without a turbofish
  (`query_as::<_, Row>(...)`), and a `.query(` method on any client.
- **The SQL argument of sqlx's checked macros:** `query!`, `query_scalar!` and
  their `_unchecked` forms take it first; `query_as!` takes it after the row
  type.
- **A `const` or `static` `&str` that holds a statement:** one that opens with
  a statement keyword (`SELECT`, `INSERT`, `UPDATE`, `DELETE` or `WITH`)
  and has a clause such as `FROM`, `INTO`, `SET`, `WHERE`, `VALUES` or `JOIN`.
  A const holding prose (`"Select an option"`) or a bare column list is not
  SQL.

- **A `format!` template that holds a statement,** by the same test with both
  keywords in capitals: templates also build messages ("Select a unit from
  {list}"), and fixing one of those would change text a person reads. Each
  `{...}` slot is one opaque item, judged and rewritten as an identifier
  would be, and comes back byte for byte; `{{` and `}}` are text. The
  arguments after the template are never touched.

Not judged: SQL passed by name (a variable, a `&sql`, a function's result),
the path given to `query_file!`, and functions whose names only resemble a
query function (`run_query`, `query_unchecked`). A template is judged where
it is written, not where its result is passed.

**In TypeScript:** the first argument of a `.query(` or `.query<T>(` call on
any receiver, when it reads as a statement by the same test as a Rust const.
`BEGIN`, `COMMIT` and `ROLLBACK` are commands, not queries, and are left
alone. A `${...}` interpolation is one opaque item: its contents are never
judged or changed.

## What check reports

`check` reports each finding as `file:line: [rule] message`. What each rule
reports, with an example and what `fix` does about it, is in
[rules.md](rules.md). `check` does not judge indentation, keyword case or line
length; `fix` brings an indented body flush-left even so, and leaves the rest
as written.

## What fix writes

`fix` rewrites a literal's whitespace and delimiters, and nothing else:

- **The literal:** a Rust literal becomes `r##"..."##`, a TypeScript one a
  template literal, each delimiter on a line of its own and the closing one
  flush-left. Rust line continuations (`\` at a line's end) are dropped with
  the indentation after them.
- **The body:** brought flush-left as a block, keeping its inner indentation.
  Blank lines at the ends go; those inside stay. Windows line endings stay
  Windows line endings.
- **A one-line statement:** broken at its clauses, each starting a line:
  `SELECT` (after a `WITH`, a `UNION` or an `INSERT`), `FROM`, every kind of
  `JOIN`, `WHERE`, `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `OFFSET`,
  `UNION`, `VALUES`, `ON CONFLICT`, `SET`, `RETURNING` and the locking clauses
  (`FOR UPDATE`, ...). `AND` and `OR` start a line indented 4 under the
  condition they continue. `DELETE FROM` stays together, and a clause word
  inside parentheses, quotes or another word is not a clause.
- **Lists:** several items on a line go one per line. A keyword holding the
  first of several items gets a line to itself, with the items indented 4
  under it. An `INSERT`'s column list and a single `VALUES` row open after
  their `(` and close with `)` on a line of their own, at the opening line's
  indent. Several rows go one per line under `VALUES`, as do several
  assignments under `SET`.
- **Conditions:** in a `WHERE`, `HAVING` or join `ON`, each further `AND` or
  `OR` outside parentheses starts a line, indented 4 under the clause. The
  `AND` of a `BETWEEN` and anything inside `CASE ... END` stay where they
  are.
- **A query in parentheses over several lines** (a CTE's body, an `EXISTS`,
  a subquery) is laid out like a statement, by all of the above. One whose
  SQL starts on the `(` line is opened: the SQL goes on the lines below,
  indented 4, and the `)` on a line of its own. A subquery kept on one line
  is one item and stays as written.
- **Keyword case and spacing inside a line** are kept as written, apart from
  runs of spaces in a one-line statement, which become one.

Without `--write`, `fix` prints the changes as a unified diff and writes
nothing.

### What fix leaves for a person

Some literals cannot be rewritten safely, and `fix` reports them instead of
touching them:

- **A Rust normal string with real escapes** (`\n`, `\"`, `\t`): a raw string
  cannot hold them.
- **A quoted TypeScript string with escapes**, for the same reason.
- **Quoted text that runs across lines,** when re-indenting the body would
  change it: a multi-line `'string'`, `$$body$$` or `/* comment */` keeps
  every space it had. Such a literal may still have its delimiters fixed.

## Quoted text is never syntax

A comma, parenthesis or keyword inside quoted text is not SQL syntax, so
`check` never counts it and `fix` never breaks at it. sqlshape recognises:

- `'strings'`, with `''` inside;
- `E'escape strings'`, where `\'` does not end the string;
- `"quoted identifiers"`, with `""` inside;
- `$$dollar-quoted$$` and `$tag$dollar-quoted$tag$` strings, which are
  distinct from `$1` parameters;
- `-- comments` to the end of the line, and `/* block comments */`.

## The promises

For any input, `fix`:

1. **settles in one pass:** a second `fix` changes nothing;
2. **writes what `check` accepts:** nothing it writes is flagged, except in a
   literal it reported and left for a person;
3. **changes only layout:** with whitespace outside quoted text set aside,
   every token, every quoted span and every comment is exactly as it was.

Every test that runs `fix` asserts all three on its input, so each new case is
a test of the promises too.

## What it does not do yet

- **A statement already on several lines is not re-broken at its clauses.**
  `fix` breaks only a one-line statement; `FROM t WHERE a = 1` sharing a line
  inside a multi-line literal is left, and `check` does not flag it.
- **A subquery in parentheses is not expanded**, though the convention asks
  for it; it is neither flagged nor rewritten.
- **Long lines are not wrapped**, and there is no line-length rule.
- **Tagged templates** (`` sql`...` ``) and `.tsx` files are not read, and
  Python is not supported.
- **The query functions are fixed**, not configurable per project.

The first gap and tagged templates are ignored tests in `src/tests/gaps.rs`;
`cargo test -- --ignored` shows how far each is from passing.
