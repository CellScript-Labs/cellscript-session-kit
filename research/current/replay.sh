#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
root=$PWD
current=$root/research/current
mkdir -p target
work=$(mktemp -d "$root/target/repin.XXXXXXXX")
echo "Isolated replay in $work"
compiler=${CELLSCRIPT_REPO:-"$work/compiler.git"}
if [[ -z ${CELLSCRIPT_REPO:-} ]]; then
  git init -q --bare "$compiler"
  git -C "$compiler" fetch --no-tags --depth=1 https://github.com/CellScript-Labs/CellScript.git "$(cat "$current/compiler.rev")"
fi
compiler=$(realpath "$compiler")
baseline=$(cat "$current/translation.rev")
git cat-file -e "$baseline^{commit}" || { echo 'Use a full Git clone.' >&2; exit 1; }
mkdir "$work/project"
git archive "$baseline" | tar -xf - -C "$work/project"
cd "$work/project"
ln -s "$root/.deps" .deps
mkdir -p "$root/.deps"
lab=research/admission
node "$current/compare.mjs" "$lab" "$current" | tee "$work/comparison.json"
cmp "$current/comparison.json" "$work/comparison.json"
cp "$current"/{compiler.rev,signed.json,evidence.json} "$lab/"
if [[ -n ${CKB_SDK_REPO:-} ]]; then
  "./$lab/replay.sh" "$compiler" "$CKB_SDK_REPO"
else
  "./$lab/replay.sh" "$compiler"
fi
echo "Verified the signed deployment at $(cat "$lab/compiler.rev")"
