#!/usr/bin/env bash
# SPDX-License-Identifier: MIT
set -euo pipefail
cd "$(dirname "$0")/../.."
cmp compiler.rev research/admission/compiler.rev
./scripts/prepare.sh --node --sdk
