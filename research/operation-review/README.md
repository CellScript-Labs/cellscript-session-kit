# Transaction operations in the generated builders

[CellScript 4b653752c](https://github.com/CellScript-Labs/CellScript/commit/4b653752c8dafea7e0f4ea74c067bb3c1440216a)
compiled the [authoring v16 sources](../authoring-v16/) twice. Each
Developer build and its independently checked Architect counterpart
produced identical ELF bytes. Each mode passed 3 generated tests
and skipped 9 conditional tests.

| Entry | ELF bytes | Versus migration ELF | ProofPlan rows | Operations | Pass per mode | Skip per mode |
| --- | ---: | --- | ---: | --- | ---: | ---: |
| `src_session.cell-session` | 11552 | same | 57 | none | 3 | 9 |

These entries contain neither a packed transaction gather nor a raw hash with empty CellDeps. An empty operation list says nothing about signature requirements in other Scripts or external verification.

The [records](records.json) bind both program digests, plan digests
and the exact ordered operations. The [check](verify.mjs) verifies
the previous entry EffectFacts and all pre-existing plans. It compares
the two interfaces, typed semantics, runtime ABI, codecs, handles,
witness contracts, domains and operation lists. Only the independent
builder carries a verified bundle ID. Matching ELFs establish equal
guest code for these two build modes. A changed ELF needs its own
deployment review even when the size stays the same.

See [the SDK and transaction comparison](../dual-sdk/) and
[earlier signed receipts](../authoring-v16/signed/) for their exact
fixture and compiler revisions. This check adds no signed transactions,
deployment claims or execution measurements.

## Reproduce

Use a clean checkout with Node 22.23.2, npm 10.9.8 and TypeScript 5.9.3
on PATH. Build a separate native compiler at [compiler.rev](compiler.rev).
Run from the repository root.

```sh
CELLC=/absolute/path/to/cellc node research/operation-review/verify.mjs
```

The script builds under a temporary directory in `target/`, checks
the complete records and removes only that temporary directory.
