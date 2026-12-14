#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
# Run inside a git-archived experiment. Its locked host tools belong to its own pin.
set -euo pipefail
repo=$(realpath "${1:?supply the checkout holding the reference programs}")
mkdir .deps
for part in ckb debugger.tar.gz; do
    if [[ -e "$repo/.deps/$part" ]]; then ln -s "$repo/.deps/$part" ".deps/$part"; fi
done
if [[ -d "$repo/.deps/session-kit" ]]; then
    git clone -q --shared --no-checkout "$repo/.deps/session-kit" .deps/session-kit
    git -C .deps/session-kit checkout -q --detach "$(cat upstream.rev)"
fi
pin=$(cat compiler.rev)
if git -C "$repo/.deps/cellscript" cat-file -e "$pin^{commit}" 2>/dev/null; then
    git clone -q --shared --no-checkout "$repo/.deps/cellscript" .deps/cellscript
    git -C .deps/cellscript checkout -q --detach "$pin"
fi
./scripts/prepare.sh
