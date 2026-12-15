#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run after scripts/check.sh. Keep both measurement trees for inspection.
set -euo pipefail
cd "$(dirname "$0")/.."
test -s target/paired/profile.ndjson
work=$(mktemp -d "$PWD/target/context-before.XXXXXXXX")
echo "Baseline directory $work"
case "${1:-before}" in
  before) snapshot=before; base=bdfe15a7826ca306b795ebf244a256b33c04f640 ;;
  prefix) snapshot=prefix; base=c2009d21af218b8e92e077a07bec2d525c08efbf ;;
  *) echo 'Expected before or prefix' >&2; exit 1 ;;
esac
git cat-file -e "$base^{commit}" || { echo 'Use a full clone for the historical comparison.' >&2; exit 1; }
git archive "$base" | tar -xf - -C "$work"
harness=1649c49656134f1368a9a23fb8143ebdb151a049
git show "$harness:src/session.cell" | diff -u "$work/src/session.cell" -
if [[ -f .deps/debugger.tar.gz ]]; then
  mkdir -p "$work/.deps"
  cp .deps/debugger.tar.gz "$work/.deps/"
fi
# Use the trace producer that wrote the pinned historical digests.
git archive "$harness" Cargo.lock Cargo.toml tests/pair.rs examples scripts/check.sh scripts/profile.mjs | tar -xf - -C "$work"
cp "docs/results-$snapshot.json" "$work/docs/results.json"
cp "docs/profile-$snapshot.json" "$work/docs/profile.json"
(
  cd "$work"
  ./scripts/check.sh
)
node scripts/compare-context.mjs "$work/target/paired/profile.ndjson" target/paired/profile.ndjson "docs/profile-$snapshot.json"
