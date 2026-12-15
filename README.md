# Session Kit in CellScript

[Signed replay on 0.40](research/checked-v17/) covers 1 entry and 87 proof records in each admission mode. Both modes passed 3 generated SDK tests. The report identifies the programs exercised on a fresh local chain.

The [v17 wire records](src/session.cell) derive fixed argument widths and offsets. The [paired VM profile](docs/CONTEXT_READS.md) includes serialized transaction and witness lengths, totals and peaks.

**[0.40 default Lock](src/session.cell)** · The original eight suites pass with both programs. Every measured refusal returns the original error.

An independent Grand Translation research implementation of Luong Thanh Tung's
[CKB Session Kit](https://github.com/luongthanhtung03/ckb-session-kit/tree/7a7820d14643d9c878217965b8e6c0af1eacd0f6)
2.7.0 [session Lock](https://github.com/luongthanhtung03/ckb-session-kit/blob/7a7820d14643d9c878217965b8e6c0af1eacd0f6/contracts/session-lock/src/main.rs).
The upstream and new work use MIT. See [notices](NOTICE.md).

[The CellScript Lock](src/session.cell) implements owner, delegated payment
and deadline return paths, including token and recipient restrictions.
This scope covers the on-chain Lock. Wallet key storage, the browser library
and the demo remain upstream. The evidence establishes sample agreement.
Production equivalence and deployment remain unapproved.

## Maintainer Invitation

We invite Luong Thanh Tung and the upstream maintainers to claim this
implementation, contribute, or take over long-term maintenance. We can
grant maintainer access, hand over the project and, by mutual agreement,
transfer the full repository history to your preferred GitHub organisation.
We would gladly support the work through CellScript compiler and tooling
improvements. The project remains independent and implies no affiliation
or endorsement.

## Results

- [Fresh 0.40 signed replay](research/context-reads/) committed 12 transactions
  and matched 19 refusals. Both SDK modes admitted all 5 native spends.

- [Eight upstream suites](docs/observations.json) passed 831 tests on the
  Linux Rust reference and again on CellScript with 148 skipped in each run. The paired debugger observed
  **12,893 identical numeric exits** across 11,650 distinct fixture and group
  index pairs. All 8,788 refusals match, covering codes 10 through 24.
  A VM0 execution fault occurred on both sides and is reported separately.
- [Context read measurements](docs/CONTEXT_READS.md) across the full corpus show
  a 42.6% drop in guest cycles with unchanged Lock source. The ratio to Rust
  fell from 2.145 to 1.231. Peak stack fell from 4,160 bytes in the
  prefix build to 2,864 bytes.
- [31 focused Data2 comparisons](docs/results.json) cover authority,
  overflow, token extensions, group consistency, the return fee boundary
  and raw witnesses. [Compiler evidence](docs/compiler.json) records
  87 covered ProofPlan records, zero strict issues and entry effects.
- [Signed node archive](docs/signed.json) spans Rust, native and mixed
  sessions. Each arm committed opening, delegated spending, owner
  revocation and permissionless return. There were 19 expected dry-run
  refusals across the three arms. The deployment is a separate transaction.
- [Recipe and ProtocolBundle](research/admission/README.md) replay five
  native-bearing transactions from the same signed deployment in
  Developer and Architect modes. The remaining seven transactions have
  no executing native group and fail empty-bundle admission as expected.

See [measurement and migration details](docs/VERIFICATION.md) and the
[CellScript feedback register](CELLSCRIPT_FEEDBACK.md).

## Reproduce

Use Linux x86_64, Git, curl, Node 22 with npm, a native Rust build
environment, Rust 1.97.1 with rustfmt and Clippy, and Rust 1.99.0 with
`riscv64imac-unknown-none-elf`. Run from the repository root.

```sh
./scripts/check.sh
./scripts/replay-signed.sh
./research/admission/replay.sh
```

The first command fetches pinned sources, checks the debugger archive and
Rust guest hashes, rebuilds the native artifact, runs both VM experiments
and compares snapshots. The second includes the first and checks archived
signatures, genesis, block inclusion, per-group costs and rejects. The third adds both SDK checks. To
generate a new disposable local chain, run `./scripts/node.sh` with
`CKB_BIN` pointing at a build of [the pinned revision](node/ckb.rev),
or install Rust 1.95.0 and the CKB build prerequisites for the fallback
source build. Keys are ephemeral. Fresh receipts stay under `target/`.
No public RPC or wallet is required.
