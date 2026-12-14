# Signed transactions with the 0.40 context read compiler

The [Session Lock](../../src/session.cell) built from
[b577beb0](https://github.com/CellScript-Labs/cellscript-session-kit/tree/b577beb0d234cfa0d0e244eb2791fecfddb86fe6)
and [compiler cb1f9595](https://github.com/CellScript-Labs/CellScript/commit/cb1f9595111c7a1c424dcd61e79f18c9127dc2c7)
matches the [measured guest](../../docs/CONTEXT_READS.md) byte for byte.
Both compiler modes emit 11,112 bytes with SHA-256
`63462c7a2af58ad03a3f63bcadf2b57a3a1c0dd55ab8f17badff2c2175b9fa3a`.
All 87 proof records, the effect summary and zero strict findings match
the [earlier run](../admission/evidence.json).

A new [local deployment](signed.json) committed all twelve transactions.
The [two SDK checks](evidence.json) covered the same input indices, group
identities and fees for each native spend. The seven other transactions
had no native Session group. Both modes refused to certify an empty native
bundle for them. CKB accepted them under the actual programs.

| Trial | Committed | Native admission in both modes | Matched refusals |
| --- | ---: | --- | ---: |
| Rust | 4 | None | 6 |
| CellScript | 4 | Payment, owner revocation, deadline return | 6 |
| Mixed | 4 | Payment and owner revocation | 7 |

[The comparison](check.mjs) requires new transaction hashes and checks
the ordered refusal labels, error codes, Script identities and locations
against the [previous signed run](../../docs/signed.json). The node
replay separately checks inclusion, signatures, VM results and modified
receipts. Fresh keys and OutPoints change the signed bytes. Use the fixed
debugger corpus for performance comparisons.

## Reproduce

Use the [project prerequisites](../../README.md#reproduce) and a full
clone containing the [source revision](translation.rev). Run the default
check to build the two reference binaries. Supply Git checkouts containing
the [compiler](compiler.rev) and [SDK](../admission/sdk.rev) commits.

```sh
./scripts/check.sh
./scripts/prepare.sh --node
./research/context-reads/replay.sh ../CellScript ../ckb-sdk-rust
```

The replay extracts pinned sources under `target/`, verifies the new
guest against the earlier binary, executes the signed receipts and
rebuilds both admission reports. It requires an exact match with the
saved report. Set `REFERENCE_DIR` to reuse a prior checked target directory.

For a new deployment, prepare the [node checkout](../../node/ckb.rev)
with `./scripts/prepare.sh --node`, point `CKB_BIN` at the same integration
binary recorded in the receipt and append `--fresh`. The trial writes
its own receipts in the isolated directory. No public RPC is involved.
This evidence covers the stated paths on a local chain. It grants no
production equivalence or deployment approval.
