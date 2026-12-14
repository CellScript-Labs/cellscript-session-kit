#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/.."
export CARGO_BUILD_JOBS=4 CARGO_PROFILE_DEV_DEBUG=0
unset CARGO_TARGET_DIR DEADLINE_LOCK_BINARY PREVIOUS_LOCK_BINARY
./scripts/prepare.sh
root=$PWD
mkdir -p target/paired target/corpus .deps/debugger
if [[ ! -f .deps/debugger.tar.gz ]]; then
  curl -fsSL --retry 3 https://github.com/nervosnetwork/ckb-standalone-debugger/releases/download/v1.1.1/ckb-debugger_v1.1.1_x86_64-unknown-linux-gnu.tar.gz -o .deps/debugger.tar.gz
fi
echo '0dee02804af46386527c8bb94c2ee63592594ca1ec952ea42ffa9df07a9f005e  .deps/debugger.tar.gz' | sha256sum -c -
tar -xzf .deps/debugger.tar.gz -C .deps/debugger
(
  cd .deps/session-kit
  npm ci --no-audit --no-fund --ignore-scripts
  cd contracts/session-lock
  cargo +1.99.0 build --locked --release
  cp target/riscv64imac-unknown-none-elf/release/session-lock "$root/target/rust-lock"
)
echo 'b94dbe5e8c28c5cb16bbff73e77991799210162263b67d332eaa99365c969edb  target/rust-lock' | sha256sum -c -
cargo fmt --check
cargo run --locked
cmp docs/compiler.json target/compiler.json
cargo test --locked --test pair
cargo build --locked --example paired-debugger
ln -sfn "$root/target/debug/examples/paired-debugger" target/paired/ckb-debugger
: >target/paired/observations.ndjson
export SESSION_DEBUGGER="$root/.deps/debugger/ckb-debugger" SESSION_OUTPUT="$root/target"
export REQUIRE_LOCK_TESTS=1 HOST_LOCK_BUILD=1
suites=(test/{session-lock,deadline-revoke,deadline-fuzz,deadline-library,property-fuzz,property-groups,property-library,property-subscription}.test.ts)
(
  cd .deps/session-kit
  PATH="$root/target/paired:$PATH" ./node_modules/.bin/vitest run --maxWorkers=3 \
    "${suites[@]}" \
    2>&1 | tee "$root/target/pair.log"
  grep -Eq '831 passed.*148 skipped' "$root/target/pair.log"
  PATH="$root/.deps/debugger:$PATH" DEADLINE_LOCK_BINARY="$root/target/artifacts/session-lock.elf" \
    ./node_modules/.bin/vitest run --maxWorkers=3 "${suites[@]}" 2>&1 | tee "$root/target/direct.log"
  grep -Eq '831 passed.*148 skipped' "$root/target/direct.log"
  PATH="$root/.deps/debugger:$PATH" DEADLINE_LOCK_BINARY="$root/target/artifacts/session-lock.elf" PRINT_CYCLES=1 \
    ./node_modules/.bin/vitest run test/deadline-revoke.test.ts -t 'return mode with 1, 4 and 16 inputs'
)
node scripts/observations.mjs
cargo run --locked --example profile-corpus
node scripts/profile.mjs
cmp docs/profile.json target/profile.json
cmp docs/observations.json target/observations.json
