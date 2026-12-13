#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide a compiler clone containing compiler.rev}")
sdk=$(realpath "${2:?provide a CKB SDK clone containing research/admission/sdk.rev}")
ref=$(realpath "${REFERENCE_DIR:-$repo/target}")
: "${CELLC:?provide an absolute path to cellc built at compiler.rev}"
[[ "$CELLC" = /* && -x "$CELLC" ]]
mkdir -p "$repo/target"
stage=$(mktemp -d "$repo/target/dual-sdk.XXXXXXXX")
trap 'rm -r -- "$stage"' EXIT
git -C "$repo" archive "$(cat "$lab/source.rev")" | tar -x -C "$stage"
cd "$stage"
base=research/authoring-v16
signed=research/authoring-v16/signed
(cd "$signed" && sha256sum --check receipts.sha256)
driver=research/admission
deps=target/admission-deps
mkdir -p "$deps"/{cellscript,ckb-sdk-rust} target
git -C "$compiler" archive "$(cat "$lab/compiler.rev")" | tar -x -C "$deps/cellscript"
git -C "$sdk" archive "$(cat "$driver/sdk.rev")" | tar -x -C "$deps/ckb-sdk-rust"
cp "$lab/compiler.rev" "$driver/compiler.rev"
cp "$lab/compiler.rev" compiler.rev
export ARTIFACT_DIR="$stage/target/compiled"
node "$base/verify.mjs"
cp -R "$base/source/." ./
cp "$lab/package.lock" research/admission/package/Cell.lock
mkdir -p target/artifacts target/admission-review
ln -s "$ref/rust-lock" target/rust-lock
cp "$ARTIFACT_DIR/src_session.cell-session.elf" target/artifacts/session-lock.elf
sed 's@  target/admission-review/@  target/artifacts/@' "$signed/programs.sha256" | sha256sum --check
cp "$signed/signed.json" "$driver/"
export SDK_CLI="$CELLC" CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-"$repo/target/dual-sdk-cargo"}
cargo run --locked --manifest-path "$driver/Cargo.toml"
node "$lab/binding.mjs"
cmp target/admission-review/evidence.json "$lab/evidence.json"
