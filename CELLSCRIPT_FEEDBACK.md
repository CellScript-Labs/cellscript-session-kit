# CellScript feedback register

## Default Lock at [43aa64ee](compiler.rev)

The [Lock](src/session.cell) maps 15 named errors in the upstream order. The original eight suites give 831 passes and 148 skips on each ELF. The [debugger corpus](docs/observations.json) has zero exit differences. The [signed replay](research/admission/) uses that same ELF in both assurance modes. The [context read experiment](docs/CONTEXT_READS.md) cut cycles from 436,857,269 to 250,804,287. Rust used 203,671,738. The 2,864-byte native stack peak and 236,433 ECALLs still exceed the Rust peaks and counts of 1,328 and 190,883. Investigate temporary storage and repeated source scans on the 16-token return without changing rejection order.

## Authoring v16 · Migration evidence

All 1 selected entries retained their ELF and EffectFacts digests. Rebuild the package interface, typed evidence and scheduling sidecars together. See the [pinned comparison and reproduction](research/authoring-v16/README.md). The scheduler now requires instance binding. Preserve the historical compiler pin when replaying earlier evidence.

The table records historical observations at 1f465296 and c4a998a8.

| Finding | Severity and revision | Minimal case and observation | Recommendation |
| --- | --- | --- | --- |
| Checked arithmetic | High, 1f465296 | Accumulate two group capacities, one at u64 max. Initial plain addition let 36 upstream invocations through where Rust returned 15. The explicit remaining-headroom guard now rejects the overflow. | Document scalar overflow behavior and provide a typed checked sum. Keep the capacity-overflow fixture. |
| Numeric exits | Medium, 1f465296 | A missing authority rejects with 11 in Rust and 5 in the boolean Lock. All 8,788 measured refusals differed numerically. | Preserve verdict-first acceptance and offer optional [Failure ABI](https://github.com/CellScript-Labs/CellScript/issues/143) mapping for clients that require it. |
| Repeated script reads | Medium, 1f465296 | Upstream deadline return with 16 token inputs exceeded the 200,000-cycle guard at 244,537. Caching the first validated Type hash reduced it to 185,561. Scanning one authority for a single group reduced it to 149,285. | Reuse immutable group facts and support bounded subviews at a dynamic Script.args offset. Retain the original cycle guard. |
| Width and frame cost | Medium, 1f465296 | The 31-case trace peaked at 6,160 stack bytes versus 1,328 for Rust. Widening the capacity sum and casting back to u64 is rejected even after a range check. | Measure helper storage and offer checked narrowing. Current code checks the remaining amount before addition. |
| Raw slots and composition | Medium, c4a998a8 | The mixed payment has ordinary, opaque, empty and extra slots. A raw slot requires a whole-slot writer. The packer explicitly supplies ownership and distinguishes the secp-covered extra slot. | Keep lossless transport available separately from automatic signing. An output rejected by the old recipient policy needs a different authorized spend. See [witness composition](https://github.com/CellScript-Labs/CellScript/issues/144). |
| Temporal access | Low, 1f465296 | Group input iteration uses the legacy raw since accessor. Diagnostics suggest the typed property, which requires a typed input view. | Provide typed since access for opaque group inputs and document raw flag handling for historical protocols. |

The [recorded results](docs/VERIFICATION.md) retain direct compatibility
failures separately from the paired execution gate. The upstream tests,
node and signature policy are unchanged.

## 0.40 deployment identity · High for deployed clients · b52e7e278

Run [the signed comparison](research/current/) against the previous admission study. Rebuilding the same source changes the identity of 1 program. Keep the old dependencies available to spend existing Cells. A fresh deployment needs its own builders and signatures. Each assurance mode rebuilt 5 signed transactions exactly. The ELF shrank by 216 bytes. The measured effects, proof counts and admission outcomes agree. No in-place migration is claimed.

## Frozen source and SDK replay at 48f9aa41b

The [dual-mode replay](research/dual-sdk/) fixes each package to
the same source closure as the signed artifact. A lock for the earlier
source failed with E2610. Regenerating the dependency-free locks once
and verifying the resulting ELF and metadata in both modes allows
reproduction without changing the earlier evidence.
