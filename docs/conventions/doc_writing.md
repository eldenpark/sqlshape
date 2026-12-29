# Writing docs

How the pages under `docs/` and the repository's READMEs are written.

## One home per fact

**A fact, a procedure or a decision lives on one page; everywhere else links
it.** Written twice, it drifts into two versions, and the stale one is the one
somebody finds. When a page needs another's fact, link the section
(`[the rules](conventions/embedded_sql.md#rules)`) instead of restating it.
When content moves, move it, and fix the links to it in the same change.

## A README is a thin index

**A `README.md` says what its directory is for and where to go next, and
nothing else.** One short paragraph, then a list of the pages beside it, one
line each saying what that page answers. Explanations, procedures and tables
live in a page the README links.

- **What goes in:** the paragraph (what the directory holds, and "for X, see
  Y" for a reader in the wrong place), then the pages, as
  `[name.md](name.md): what it answers`, in the order a newcomer would read
  them, and each subdirectory's README.
- **The root README** is the one exception in size, because it is where a
  visitor decides whether to use the tool: what it is, examples of what it
  does, how to install and start, how it compares with the alternatives, and
  where the rest is.
- **Why:** it is the page everyone opens first and reads least. A README that
  also explains things buries the list, and its explanations go stale out of
  sight; one that only lists pages grows by a line per page.
- **Pointer pages are deleted, not kept.** A page that only repeats an index,
  or says "moved to", goes, with its links fixed.
- **Upkeep:** a new page adds its line to its README in the same commit.

## Docs hold decisions, not the code's details

A doc says what the tool does and why, at the level a user relies on: the
rules, the promises, the known gaps. It does not copy the code's internals (a
regex, a list of keywords, a function name) that the code and its tests already
state and that would drift the moment the code changes. When a reader needs
the exact behaviour, point them at the tests, which are written to be read as
the specification.

## Links are relative

Link other pages by relative path (`../README.md`, `conventions/`), so the
docs work in any checkout, on any forge, and offline.
