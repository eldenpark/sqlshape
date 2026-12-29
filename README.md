# sqlshape

Check and format the SQL inside your Rust and TypeScript string literals, so it
reads as if it lived in its own `.sql` file: one clause per line, one item per
line, flush-left, in a literal that never needs escaping.

```rust
sqlx::query("SELECT id, name FROM members WHERE group_id = $1")
```

becomes

```rust
sqlx::query(r##"
SELECT
    id,
    name
FROM members
WHERE group_id = $1
"##)
```

Only whitespace and the literal's delimiters ever change: quoted text,
comments and every token of the SQL come through as they were.

## Getting started

```sh
cargo install --git https://github.com/eldenpark/sqlshape

sqlshape check              # report literals that break the convention
sqlshape fix                # show, as a diff, what fix would change
sqlshape fix --write        # change the files
```

Paths default to `.`. Directories are walked honouring `.gitignore`, skipping
hidden entries, `target` and `node_modules`. `check` exits 1 when it finds
something.

A codebase with many findings already can adopt it without fixing them all
first: record each file's count with
`sqlshape check --baseline sqlshape-baseline.txt --write-baseline`, then run
`sqlshape check --baseline sqlshape-baseline.txt` in CI. A file fails only when
it gains findings; rewrite the baseline when one comes down.

## Documentation

- [docs/](docs/README.md): what sqlshape formats, and the convention it
  enforces.

## License

MIT or Apache-2.0, at your option.
