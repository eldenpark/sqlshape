# Documentation

What sqlshape does and the convention behind it. For installing and running
it, see the [root README](../README.md).

- [rules.md](rules.md): each rule `check` reports, with an example and what
  `fix` does about it.
- [what_it_formats.md](what_it_formats.md): which literals count as SQL, what
  `check` reports, what `fix` writes, what it promises never to change, and
  what it does not do yet.
- [ci.md](ci.md): running a pinned release in CI, and why the checksum and the
  version live in your repository.
- [releasing.md](releasing.md): cutting a release, the decisions behind how
  it ships, and what to do when a release goes wrong.
- [conventions/](conventions/README.md): the embedded-SQL convention sqlshape
  enforces, and how this repository's own docs are written.
