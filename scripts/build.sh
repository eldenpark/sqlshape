#!/usr/bin/env bash
# Check and build sqlshape the way CI does: tests, clippy with warnings as
# errors, the minimum Rust version when its toolchain is installed, then a
# release build. Run it before pushing; scripts/release.sh runs it too.
#
#   scripts/build.sh          # check, then build target/release/sqlshape
#   scripts/build.sh --dist   # also build this machine's release archive with
#                             # dist and verify it against its checksum
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

dist=0
for arg in "$@"; do
  case "$arg" in
    --dist) dist=1 ;;
    -h | --help) sed -n '2,9p' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) echo "build.sh: unknown argument: $arg" >&2; exit 2 ;;
  esac
done

started=$SECONDS
step() { printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*"; }

msrv=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)

step "tests"
cargo test --locked --quiet

step "clippy, warnings as errors"
cargo clippy --locked --quiet --all-targets -- -D warnings

if grep -q "^$msrv-" < <(rustup toolchain list 2>/dev/null); then
  step "builds on Rust $msrv, the minimum supported"
  cargo "+$msrv" check --locked --quiet --all-targets
else
  step "skipped: Rust $msrv is not installed (CI checks it;" \
    "rustup toolchain install $msrv --profile minimal to check it here)"
fi

step "release build"
cargo build --locked --quiet --release
step "built target/release/sqlshape ($(target/release/sqlshape --version))"

if ((dist)); then
  host=$(rustc -vV | sed -n 's/^host: //p')
  step "release archive for this machine ($host), with dist"
  dist build --artifacts=local --target "$host" --output-format=json > /dev/null
  for sum in target/distrib/*.tar.xz.sha256 target/distrib/*.zip.sha256; do
    [[ -e "$sum" ]] || continue
    (cd target/distrib && sha256sum --check --quiet "$(basename "$sum")")
    step "verified ${sum%.sha256}"
  done
fi

step "done in $((SECONDS - started)) s"
