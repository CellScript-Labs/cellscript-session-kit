#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run after scripts/check.sh. Keep both measurement trees for inspection.
set -euo pipefail
cd "$(dirname "$0")/.."
test -s target/paired/profile.ndjson
work=$(mktemp -d "$PWD/target/context-before.XXXXXXXX")
echo "Baseline directory $work"
base=bdfe15a7826ca306b795ebf244a256b33c04f640
git cat-file -e "$base^{commit}" || { echo 'Use a full clone for the historical comparison.' >&2; exit 1; }
git archive "$base" | tar -xf - -C "$work"
diff -u "$work/src/session.cell" src/session.cell
if [[ -f .deps/debugger.tar.gz ]]; then
  mkdir -p "$work/.deps"
  cp .deps/debugger.tar.gz "$work/.deps/"
fi
cp Cargo.{lock,toml} "$work/"
cp tests/pair.rs "$work/tests/"
cp -R examples/. "$work/examples/"
cp scripts/{check.sh,profile.mjs} "$work/scripts/"
cp docs/results-before.json "$work/docs/results.json"
cp docs/profile-before.json "$work/docs/profile.json"
(
  cd "$work"
  ./scripts/check.sh
)
node scripts/compare-context.mjs "$work/target/paired/profile.ndjson"
