#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
compiler=$(realpath "${1:?provide the compiler checkout}")
sdk=$(realpath "${2:?provide the SDK checkout}")
base=target/admission-deps
mkdir -p "$base"
extract() {
  local dir=$1 rev=$2 src=$3
  git -C "$src" cat-file -e "$rev^{commit}"
  local tmp
  tmp=$(mktemp -d "$base/$dir.XXXXXXXX")
  git -C "$src" archive "$rev" | tar -x -C "$tmp"
  if [[ -d "$base/$dir" ]]; then
    diff -qr "$tmp" "$base/$dir"
    find "$tmp" -depth -delete
  else
    mv -T "$tmp" "$base/$dir"
  fi
}
extract cellscript "$(cat research/admission/compiler.rev)" "$compiler"
extract ckb-sdk-rust "$(cat research/admission/sdk.rev)" "$sdk"
