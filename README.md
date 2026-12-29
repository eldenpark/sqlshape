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

A codebase with many findings already can adopt it without fixing them all
first: record each file's count with
`sqlshape check --baseline sqlshape-baseline.txt --write-baseline`, then run
`sqlshape check --baseline sqlshape-baseline.txt` in CI. A file fails only when
it gains findings; rewrite the baseline when one comes down.

## Documentation

- [docs/](docs/README.md): what sqlshape formats, the convention it enforces,
  running it in CI and releasing it.
- [CHANGELOG.md](CHANGELOG.md): what each release changes.

## License

MIT or Apache-2.0, at your option.
