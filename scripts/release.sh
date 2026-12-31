#!/usr/bin/env bash
# Cut a release: bump the version, put CHANGELOG.md's Unreleased entries
# under the version's heading, commit, tag vX.Y.Z and push, which starts
# .github/workflows/release.yml to build the binaries and publish the GitHub
# Release. Without --go it checks everything and prints what it would do.
#
#   scripts/release.sh 0.2.0               # dry run
#   scripts/release.sh 0.2.0 --go          # bump, commit, tag, push
#   scripts/release.sh 0.2.0 --go --crates-io
#                                          # and publish to crates.io, which
#                                          # can never be undone (only yanked)
#
# It refuses unless on main, with a clean tree that matches origin/main, and
# a new version higher than the current one. A version with a suffix
# (0.2.0-rc.1) is published as a prerelease.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

version="" go=0 crates_io=0
for arg in "$@"; do
  case "$arg" in
    --go) go=1 ;;
    --crates-io) crates_io=1 ;;
    -h | --help) sed -n '2,15p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) echo "release.sh: unknown flag: $arg" >&2; exit 2 ;;
    *) version="${arg#v}" ;;
  esac
done

started=$SECONDS
step() { printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*"; }
fail() { echo "release.sh: $*" >&2; exit 1; }

[[ -n "$version" ]] || fail "give the version to release, e.g. scripts/release.sh 0.2.0"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]] ||
  fail "$version is not a version like 1.2.3 or 1.2.3-rc.1"
tag="v$version"
current=$(sed -n '0,/^version = "\(.*\)"/s//\1/p' Cargo.toml)

step "checking the repository"
[[ "$(git branch --show-current)" == main ]] || fail "not on main"
[[ -z "$(git status --porcelain)" ]] || fail "the tree has changes; commit or remove them first"
git fetch --quiet --tags origin main
[[ "$(git rev-parse HEAD)" == "$(git rev-parse origin/main)" ]] ||
  fail "main is not origin/main; pull or push first"
! git rev-parse --quiet --verify "refs/tags/$tag" > /dev/null || fail "tag $tag already exists"
[[ "$version" != "$current" ]] || fail "$version is already the version in Cargo.toml"
[[ "$(printf '%s\n%s\n' "$current" "$version" | sort -V | tail -1)" == "$version" ]] ||
  fail "$version is lower than the current $current"
# The notes for the release are what "## Unreleased" holds; the release
# commit puts them under the version's own heading.
notes=$(awk '/^## Unreleased$/ {on = 1; next} on && /^## / {exit} on && NF' CHANGELOG.md)
[[ -n "$notes" ]] || fail "CHANGELOG.md has nothing under ## Unreleased; say what $version changes first"
heading="## $version - $(date +%F)"
step "releasing $current -> $version as $tag"

step "build and checks"
scripts/build.sh

step "the release workflow matches dist's config"
dist generate --check > /dev/null || fail "release.yml is out of date; run dist generate and commit it"

if ((!go)); then
  step "dry run; with --go it would:"
  echo "  set version = \"$version\" in Cargo.toml and Cargo.lock"
  echo "  put CHANGELOG.md's Unreleased entries under \"$heading\""
  echo "  commit \"release: $tag\" and tag it $tag"
  echo "  push main and $tag to origin, which starts the release workflow"
  ((crates_io)) && echo "  cargo publish $version to crates.io"
  exit 0
fi

step "bumping the version"
sed -i.bak "0,/^version = \"$current\"/s//version = \"$version\"/" Cargo.toml && rm Cargo.toml.bak
cargo update --quiet -p sqlshape --offline
[[ "$(git diff --numstat | awk '{s += $1} END {print s}')" == 2 ]] ||
  fail "the bump changed more than the two version lines; see git diff"
step "dating the changelog: $heading"
sed -i.bak "0,/^## Unreleased\$/s//## Unreleased\n\n$heading/" CHANGELOG.md && rm CHANGELOG.md.bak
[[ "$(git diff --numstat CHANGELOG.md | awk '{print $1 "+" $2}')" == "2+0" ]] ||
  fail "dating the changelog changed more than its two heading lines; see git diff"

step "committing and tagging $tag"
git commit --quiet -m "release: $tag" Cargo.toml Cargo.lock CHANGELOG.md
git tag -a "$tag" -m "sqlshape $version"

step "pushing main and $tag"
git push --quiet origin main
git push --quiet origin "$tag"

if ((crates_io)); then
  step "publishing $version to crates.io"
  cargo publish --locked
fi

repo=$(gh repo view --json nameWithOwner --jq .nameWithOwner 2>/dev/null || echo "")
step "done in $((SECONDS - started)) s"
echo
echo "The release workflow is building $tag:"
echo "  gh run list --workflow release.yml --limit 1"
if [[ -n "$repo" ]]; then
  echo "  https://github.com/$repo/releases/tag/$tag"
fi
