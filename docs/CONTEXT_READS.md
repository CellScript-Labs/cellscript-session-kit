# Transaction context reads on the Session Lock

The [original Lock](https://github.com/CellScript-Labs/cellscript-session-kit/blob/1649c49656134f1368a9a23fb8143ebdb151a049/src/session.cell) ran on the [initial compiler](https://github.com/CellScript-Labs/CellScript/commit/246a0694582619ed54f2f2d2f53d1fc730713fe9),
the [prefix optimization](https://github.com/CellScript-Labs/CellScript/commit/7934bf2cdd4f324ccecf14509ee28baea7f1cd21) and the
[selected compiler](https://github.com/CellScript-Labs/CellScript/commit/43aa64eeb9edc2f0a9a4cc054c4c3f683c273934).
The Rust guest, upstream tests, fixture bytes, selected input indices and
repetition counts stayed fixed. All three compiler runs returned the Rust numeric
exit on all 12,893 invocations. The single VM0 fault in both guests has
no numeric exit and is excluded from all totals.

| Weighted corpus | Rust | Initial | Prefix | Selected |
| --- | ---: | ---: | ---: | ---: |
| Debugger cycles | 203,671,738 | 436,857,269 | 262,616,484 | 250,804,287 |
| Cycles relative to Rust | 1.000 | 2.145 | 1.289 | 1.231 |
| Instructions | 45,100,099 | 126,619,548 | 49,731,763 | 49,362,435 |
| ECALL instructions including exit | 190,883 | 300,222 | 259,842 | 236,433 |
| Peak observed stack in bytes | 1,328 | 4,224 | 4,160 | 2,864 |
| Peak touched guest pages in bytes | 24,576 | 24,576 | 24,576 | 20,480 |
| ELF bytes | 9,432 | 12,648 | 11,232 | 11,112 |

The selected compiler used 42.6% fewer cycles than the initial build
and 4.5% fewer than the prefix build. All 4,105 successes and 8,788
rejections used fewer cycles and less stack than the prefix build.
ECALL counts fell in 11,410 runs and stayed level in 1,483. Instructions
fell in 12,021 runs, stayed level in 36 and rose in 836. No invocation
touched more guest pages. The peak stack is still 2.16 times Rust's.
The ECALL gap narrowed from 36.1% to 23.9%.

## Current v17 replay

The [current Lock](../src/session.cell) derives byte widths from fixed records.
The [pinned compiler](../compiler.rev) produced the same 11,112-byte ELF for
the manual and typed layouts. We replayed 11,650 distinct fixture/index pairs
with the original weights and debugger observations. The [profile](profile.json)
matches every earlier numeric exit, cycle count, instruction count, syscall
histogram and memory observation. The replay reuses the recorded inputs.

| 12,893 measured invocations | Rust total | CellScript total | Rust peak | CellScript peak |
| --- | ---: | ---: | ---: | ---: |
| Cycles | 203,671,738 | 250,804,287 | 72,736 | 85,151 |
| Instructions | 45,100,099 | 49,362,435 | 13,513 | 15,745 |
| ECALLs | 190,883 | 236,433 | 91 | 101 |
| Serialized transaction bytes | 9,921,131 | 10,398,172 | 3,243 | 3,280 |
| Packed witness vector bytes | 364,355 | 364,355 | 378 | 378 |
| Witness payload bytes | 246,007 | 246,007 | 350 | 350 |

The [substitution harness](../examples/support/substitute.rs) keeps the original
code dependency for other groups and appends a CellDep for the tested Lock.
That accounts for all 37 additional bytes per invocation. A deployment that
replaces a code dependency can have different transaction sizes. Both witness
measurements match in each pair. Totals sum invocations, including repeated
transactions and rejections. They do not estimate fees paid on chain.

## How to reproduce

Run the [normal checks](../README.md#reproduce) once. A full clone
can rebuild both earlier versions in separate directories under `target/`.

```sh
./scripts/context-baseline.sh before
./scripts/context-baseline.sh prefix
```

The script extracts the [initial project](https://github.com/CellScript-Labs/cellscript-session-kit/tree/bdfe15a7826ca306b795ebf244a256b33c04f640)
or the [prefix project](https://github.com/CellScript-Labs/cellscript-session-kit/tree/c2009d21af218b8e92e077a07bec2d525c08efbf),
checks the source against the pinned historical Lock and uses its trace producer.
Each checkout uses one pinned compiler. The script verifies complete
trace digests before comparing each fixture, index, count, Rust trace
and native exit. The [initial](profile-before.json),
[prefix](profile-prefix.json) and [selected](profile.json) summaries
also group measurements by exit code and syscall number.

The debugger runs each invocation independently. The [tracer](../examples/profile-corpus.rs)
then steps each of the 11,650 distinct cases under the scheduler, checks
the executable digest and matches cycles to both the script verifier
and the debugger. Duplicate trace weights apply only to additive metrics.
Memory numbers are observed maxima. Instruction counts follow the pinned
VM decoder. Synchronous syscall cycles exclude deferred work and cannot
explain the entire difference. The corpus is a test distribution. The
results give no bound on the cost of other transactions.

## Which changes mattered

The earlier runtime already cached byte ranges. A byte accessor in a
loop does not imply an ECALL on every iteration. Checking a whole range
once also removes repeated helper calls, lookups and loop instructions.
The [compiler implementation](https://github.com/CellScript-Labs/CellScript/blob/43aa64eeb9edc2f0a9a4cc054c4c3f683c273934/docs/CELLSCRIPT_BYTE_ACCESS.md#reusing-transaction-reads)
checks the full tagged source, field and accessible interval. A short
range still runs the ordinary loop and can return on the first mismatch.
Counting Cells still probes the end of the source.

The following local trials used the same selection. Each row builds on
the preceding row except where a trial was removed. Only the three
published versions above are reproducible from the pinned commits.

| Trial | Cycles | ECALLs | Stack B | Touched B | ELF B |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fixed-width hash copies | 388,930,799 | 300,222 | 4,224 | 24,576 | 12,624 |
| Script prefixes | 398,315,438 | 311,426 | 4,224 | 24,576 | 12,672 |
| Data prefix with length | 379,202,511 | 282,885 | 4,224 | 28,672 | 12,720 |
| Extra hot cache | 355,082,768 | 282,885 | 4,272 | 28,672 | 12,968 |
| Type presence and hash | 352,963,023 | 276,018 | 4,272 | 28,672 | 13,416 |
| Remove extra hot cache | 376,953,023 | 276,018 | 4,224 | 28,672 | 13,152 |
| Complete byte comparisons | 289,459,013 | 276,018 | 4,224 | 28,672 | 13,280 |
| Little-endian word loops | 278,278,677 | 276,018 | 4,224 | 28,672 | 13,368 |
| Reuse capacity after full scan | 272,491,278 | 259,842 | 4,224 | 28,672 | 13,576 |
| Native 8-byte reads | 271,709,812 | 259,842 | 4,224 | 28,672 | 13,472 |
| Exact 16-byte operands in two loads | 262,616,484 | 259,842 | 4,160 | 24,576 | 11,232 |
| Reuse scalar and fixed-value pointer slots | 262,616,660 | 259,842 | 2,864 | 24,576 | 11,232 |
| Retain input Lock hashes from the count | 253,156,383 | 236,433 | 2,864 | 20,480 | 11,864 |
| Simplify Cell source decoding | 252,047,163 | 236,433 | 2,864 | 20,480 | 11,704 |
| Loop over the four cache ways | 251,454,197 | 236,433 | 2,864 | 20,480 | 11,520 |
| Share the Lock hash hit path | 250,804,287 | 236,433 | 2,864 | 20,480 | 11,112 |

Script prefetch alone added 11,204 ECALLs. The extra hot cache cost
48 stack bytes. The selected version uses the existing cache allocation.
Reusing slots saved 1,296 peak stack bytes but added 176 cycles across
the corpus. Caching the first two transaction input Lock hashes during a
complete count saved 23,409 ECALLs. It initially increased costs for
1,483 early rejections. Sharing the hit path in the Lock hash helper
removed this regression. Trial deltas depend on their order and include
code layout effects.

## Fixed Data2 paths

These 31 checks form a separate experiment. Total group cycles were
564,628 for Rust, 1,137,595 initially, 625,269 for the prefix build
and 593,437 for the selected build. Native stack peaked at 4,160 bytes
in the first two builds and 2,864 in the last. Each pair below shows
prefix → selected. The [initial](results-before.json),
[prefix](results-prefix.json) and [selected](results.json) rows include
Rust traces, fixture hashes and whole-transaction cycles on success.

| Case | Exit | Rust cycles | Native cycles | Instructions | ECALLs | Stack B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| owner | 0 | 8085 | 8092 → 7574 | 705 → 689 | 8 → 7 | 2560 → 2000 |
| open | 0 | 17292 | 18190 → 17162 | 2797 → 2764 | 20 → 18 | 4112 → 2816 |
| capped | 0 | 20475 | 22904 → 21362 | 4427 → 4386 | 23 → 20 | 4160 → 2864 |
| short | 10 | 3591 | 3994 → 3950 | 121 → 113 | 2 → 2 | 2416 → 1856 |
| long | 10 | 3592 | 3995 → 3951 | 121 → 113 | 2 → 2 | 2416 → 1856 |
| missing | 11 | 7635 | 10227 → 9187 | 1538 → 1508 | 9 → 7 | 2560 → 2000 |
| second-young | 14 | 12569 | 15842 → 14787 | 2587 → 2540 | 16 → 14 | 4112 → 2816 |
| absolute | 14 | 10398 | 11712 → 10658 | 1783 → 1745 | 11 → 9 | 4112 → 2816 |
| above-limit | 12 | 20470 | 22855 → 21313 | 4404 → 4363 | 23 → 20 | 4160 → 2864 |
| capacity-overflow | 15 | 14763 | 16077 → 15022 | 2708 → 2661 | 16 → 14 | 4112 → 2816 |
| wrong-recipient | 13 | 18858 | 20146 → 19118 | 3784 → 3751 | 20 → 18 | 4160 → 2864 |
| split | 16 | 19100 | 19128 → 18100 | 3266 → 3233 | 20 → 18 | 4160 → 2864 |
| key-growth | 17 | 20412 | 21730 → 20192 | 4081 → 4042 | 22 → 19 | 4160 → 2864 |
| token-open | 0 | 19946 | 22208 → 21180 | 4289 → 4256 | 22 → 20 | 4160 → 2864 |
| token | 0 | 28554 | 31082 → 28492 | 7019 → 6948 | 29 → 24 | 4160 → 2864 |
| token-extension | 0 | 28554 | 31084 → 28494 | 7020 → 6949 | 29 → 24 | 4160 → 2864 |
| token-change-wide | 19 | 17418 | 19848 → 18798 | 3611 → 3568 | 20 → 18 | 4160 → 2864 |
| token-short | 19 | 10738 | 12554 → 11500 | 2206 → 2168 | 11 → 9 | 2560 → 2000 |
| token-above | 20 | 28554 | 31035 → 28445 | 6997 → 6926 | 29 → 24 | 4160 → 2864 |
| token-overflow | 15 | 13480 | 17978 → 16923 | 3686 → 3639 | 16 → 14 | 2560 → 2000 |
| token-second-foreign | 18 | 12455 | 16504 → 15449 | 3197 → 3150 | 15 → 13 | 2560 → 2000 |
| return | 0 | 13791 | 13398 → 12850 | 1854 → 1826 | 14 → 13 | 2608 → 2048 |
| return-open | 0 | 13592 | 13375 → 12827 | 1847 → 1819 | 14 → 13 | 2608 → 2048 |
| return-young | 21 | 7775 | 8973 → 8431 | 1094 → 1073 | 8 → 7 | 2608 → 2048 |
| return-fee | 24 | 13791 | 13370 → 12822 | 1840 → 1812 | 14 → 13 | 2608 → 2048 |
| return-wrong | 23 | 11646 | 12099 → 11555 | 1685 → 1659 | 12 → 11 | 2608 → 2048 |
| return-foreign | 22 | 8839 | 10441 → 9401 | 1616 → 1586 | 9 → 7 | 2576 → 2016 |
| return-token-open | 0 | 15676 | 16377 → 15829 | 3075 → 3047 | 15 → 14 | 2608 → 2048 |
| return-token-less | 23 | 15308 | 16287 → 15739 | 3023 → 2995 | 15 → 14 | 2608 → 2048 |
| return-token-16 | 0 | 72935 | 85899 → 85180 | 15994 → 15757 | 102 → 101 | 2608 → 2048 |
| return-16 | 0 | 54336 | 57865 → 57146 | 6052 → 5815 | 86 → 85 | 2608 → 2048 |
