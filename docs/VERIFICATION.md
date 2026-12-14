# Verification scope

Upstream [history](https://github.com/luongthanhtung03/ckb-session-kit/commits/7a7820d14643d9c878217965b8e6c0af1eacd0f6/contracts/session-lock/src/main.rs)
records split prevention (62b5686), key balance bounds (d067dbb), typed
Cell restrictions (f7e2cfd), token sessions (b7e0a70) and deadline return
(ab00386). The reference here is the combined 2.7.0 Lock.

## Authority and old contracts

The input Lock hash identifies authority. The owner can revoke, including
when the key is also present. A delegated spend checks every relevant
relative block interval, permits one change Cell, bounds capacity and
token outflow and, for restricted destinations, caps gains by the key.
The deadline path requires all inputs in one group, one owner output,
the applicable absolute block or timestamp condition, intact tokens
and a fee at most 100,000 shannons. Args lengths are 80, 112, 128 and
160 bytes with optional eight-byte deadline. Token inputs allow extension
bytes. Token change requires exactly 16 bytes.

No session signature or entry witness is consumed. A real wallet Lock
runs as a separate group. The mixed payment uses secp WitnessArgs at
index 0, opaque `0xcafe` for Rust, an empty native slot and a signed extra
slot. Existing deployments retain their own code hashes. In particular the
Linux guest (9,432 bytes) differs from the Windows-built testnet guest
identified by [the deployment record](https://github.com/luongthanhtung03/ckb-session-kit/blob/7a7820d14643d9c878217965b8e6c0af1eacd0f6/deployment/testnet.json).
An existing Cell can move to a new Lock only through a spend authorized by
its existing Lock. Direct code substitution is outside the migration model.

A first attempt to place two independent restricted change outputs failed
with Rust code 13. In the successful mixed trial the owner explicitly bound
the native successor as an allowed recipient at Rust session creation and
authorized full outflow of that Rust Cell. The native session independently
retained its own 100 CKB limit. The foreign Rust change control still fails.
The transaction is atomic. None of the witness bytes grant new authority.

## Execution evidence

[The recorder](../examples/paired-debugger.rs) passes the original debugger
result through to the unmodified upstream tests. It repeats each selected
session group under the same VM version, changing only that complete
script identity on matching inputs and outputs and appending its executable
dependency. A second session can be the recipient, so replacing every Lock
with the same code hash would change semantics. External groups keep
their identities. The group replay does not re-sign transactions.
The signed archive is a separate experiment.

The [observation digest](observations.json) covers all non-fault records,
including repeated invocations, sorted independently of worker scheduling.
One legacy `data` probe produced a write-on-executable-page fault in both
guests. It contributes no verdict or cycle sample. Across the remaining
12,893 invocations, Rust used 203,671,738 debugger cycles and CellScript
250,804,287. These totals weight the upstream corpus as executed.

The gate also runs the eight original suites with `DEADLINE_LOCK_BINARY`
set directly to the rebuilt CellScript ELF. This gives 831 passes and
148 skips. The original binary remains the oracle in the paired run.
All 12,893 non-fault invocations have the same numeric exit, including
8,788 refusals. Codes 10 through 24 all occur. Multiple-defect inputs
exercise the order of authority, deadline, capacity and token checks.

[Independent Data2 fixtures](../tests/pair.rs) match 11 accepts and 20
refusals, verify normalized fixture hashes and compare stepped group
cycles to authoritative execution. Synthetic overflow cases exercise
script behavior outside node-valid balances. The harness uses always-success
peers for isolation. Maximum observed stack was 1,328 bytes for Rust and
2,864 for CellScript. Touched pages peaked at 24,576 bytes for Rust
and 20,480 for CellScript.
These are sample peaks. Code Cell capacity estimates assume 61 overhead
bytes and no Type script, yielding 9,493 versus 11,173 CKB. These are
occupied-capacity estimates, not fees.

The Lock sources span 605 Rust and 245 CellScript physical lines including
comments. The Rust file carries extensive protocol documentation. The line
count excludes both harnesses and libraries and does not measure audit cost.
[Node replay](../node/src/receipts.rs) recovers both signing keys' public
identities, rebuilds block commitments and re-executes the post-deployment
groups. The archive supports local execution evidence only.
