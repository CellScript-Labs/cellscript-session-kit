#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
lab=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$lab/../.." && pwd)
compiler=$(realpath "${1:?provide the CellScript Git checkout}")
sdk=$(realpath "${2:?provide the ckb-sdk-rust Git checkout}")
case "${3:-}" in
  '') [[ $# == 2 ]] ;;
  --fresh) [[ $# == 3 ]]; : "${CKB_BIN:?provide the pinned integration node}" ;;
  *) exit 2 ;;
esac
ref=$(realpath "${REFERENCE_DIR:-$repo/target}")
mkdir -p "$repo/target"
work=$(mktemp -d "$repo/target/context-reads.XXXXXXXX")
printf 'Isolated transaction replay in %s\n' "$work"
revision=$(cat "$lab/compiler.rev")
mkdir -p "$work"/{source,trial}
git -C "$repo" archive "$(cat "$lab/translation.rev")" | tar -x -C "$work/source"
cd "$work/source"
mkdir -p .deps/{cellscript,ckb-sdk-rust} target/{artifacts,admission-review}
git -C "$compiler" archive "$revision" | tar -x -C .deps/cellscript
git -C "$sdk" archive "$(cat research/admission/sdk.rev)" | tar -x -C .deps/ckb-sdk-rust
ln -s "$repo/.deps/ckb" .deps/ckb
test "$(git -C .deps/ckb rev-parse HEAD)" = "$(cat node/ckb.rev)"
cp "$lab/compiler.rev" research/admission/
cp "$ref/rust-lock" target/
cp "$ref/artifacts/session-lock.elf" target/artifacts/
export CARGO_TARGET_DIR=$(realpath -m "${CARGO_TARGET_DIR:-$repo/target/context-host}")
export SDK_CLI="$CARGO_TARGET_DIR/debug/examples/cellc"
cargo build --locked --manifest-path research/admission/Cargo.toml --bins --examples
"$CARGO_TARGET_DIR/debug/session-admission" --build
cmp target/artifacts/session-lock.elf target/admission-review/session-lock.elf
export SESSION_RESEARCH=1 RUN_DIR="$work/trial"
if [[ ${3:-} == --fresh ]]; then
  cargo run --locked --manifest-path node/Cargo.toml -- --admission
else
  cp "$lab/signed.json" "$RUN_DIR/"
fi
cargo test --locked --manifest-path node/Cargo.toml -- --nocapture
mv docs/signed.json "$work/reference.json"
cp "$RUN_DIR/signed.json" docs/signed.json
"$CARGO_TARGET_DIR/debug/session-admission"
cp target/admission-review/evidence.json "$RUN_DIR/"
mv "$work/reference.json" docs/signed.json
if [[ $# == 2 ]]; then
  cmp "$lab/evidence.json" "$RUN_DIR/evidence.json"
fi
node "$lab/check.mjs" "$work/source" "$RUN_DIR" "$revision"
