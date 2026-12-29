# Running sqlshape in CI

Run one pinned release, checked against a checksum you keep in your
repository, and gate on `check` against a baseline. `fix` is for people: it
always exits 0, so it cannot fail a build.

## A GitHub Actions step

```yaml
- name: Check embedded SQL
  env:
    SQLSHAPE_VERSION: 0.1.1
    # The archive's .sha256 file from that release, copied here.
    SQLSHAPE_SHA256: <64 hex characters>
  run: |
    archive=sqlshape-x86_64-unknown-linux-musl.tar.xz
    curl -fsSLO "https://github.com/eldenpark/sqlshape/releases/download/v$SQLSHAPE_VERSION/$archive"
    echo "$SQLSHAPE_SHA256  $archive" | sha256sum -c -
    tar -xJf "$archive" -C "$RUNNER_TEMP" --strip-components=1 "${archive%.tar.xz}/sqlshape"
    "$RUNNER_TEMP/sqlshape" check --baseline sqlshape-baseline.txt
```

The same lines work in any CI with `curl`, `sha256sum` and `tar`. The musl
build is static, so it runs on any x86_64 Linux; on arm64 runners use
`aarch64-unknown-linux-musl`. Every archive is listed on the
[releases page](https://github.com/eldenpark/sqlshape/releases).

## Why the checksum lives in your repository

The release publishes a `.sha256` beside each archive, but fetching both at
run time only proves the download was not damaged: whoever could change the
archive could change its checksum too. A checksum committed with the version
means the binary your CI runs is the one you reviewed when you pinned it, and
a changed release fails the build instead of running.

## Why pin at all

A newer sqlshape may report findings the last one did not, or rewrite
literals differently. Unpinned, that arrives as an unrelated build failing on
code nobody touched. Pinned, it is a change of its own. To move to a new
version:

1. Read its entry in the [changelog](../CHANGELOG.md).
2. Change the version and the checksum.
3. Run `sqlshape fix --write` and `sqlshape check --baseline
   sqlshape-baseline.txt` on your code, and fix or record what is new, in the
   same change.

Run the same version on developers' machines as in CI, so the two never
disagree about a finding.

## The baseline

A file fails only when it has more findings than the baseline records, so a
codebase can adopt sqlshape without fixing everything first. Create it with
`sqlshape check --baseline sqlshape-baseline.txt --write-baseline`. When files
are fixed, `check` says so and exits 0; record the lower counts with the same
command, so the baseline only goes down. Never rewrite it to admit new
findings.
