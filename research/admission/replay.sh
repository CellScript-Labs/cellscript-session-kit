#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
lab=research/admission
compiler=$(realpath "${1:?supply a checkout containing the research compiler revision}")
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR SESSION_RESEARCH RUN_DIR
if [[ -z ${2:-} ]]; then ./scripts/prepare.sh --sdk; fi
sdk=$(realpath "${2:-.deps/ckb-sdk-rust}")
./scripts/replay-signed.sh
"$lab/prepare.sh" "$compiler" "$sdk"
host="$PWD/target/admission-host"
export SDK_CLI="$host/debug/examples/cellc"
cargo fmt --check --manifest-path "$lab/Cargo.toml"
CARGO_TARGET_DIR="$host" cargo build --locked --manifest-path "$lab/Cargo.toml" --bins --examples
"$host/debug/session-admission"
cmp "$lab/evidence.json" target/admission-review/evidence.json
SESSION_RESEARCH=1 RUN_DIR="$PWD/$lab" cargo test --locked --manifest-path node/Cargo.toml -- --nocapture | tee target/verify-research.log
grep -Fq 'test result: ok. 1 passed;' target/verify-research.log
