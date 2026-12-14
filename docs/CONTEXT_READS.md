# Transaction context reads on the Session Lock

The [same Lock](../src/session.cell) ran on the [earlier compiler](https://github.com/CellScript-Labs/CellScript/commit/246a0694582619ed54f2f2d2f53d1fc730713fe9)
and [the selected compiler](https://github.com/CellScript-Labs/CellScript/commit/7934bf2cdd4f324ccecf14509ee28baea7f1cd21).
The Rust guest, upstream tests, fixture bytes, selected input indices and
repetition counts stayed fixed. Both compiler runs returned the Rust numeric
exit on all 12,893 invocations. The single VM0 fault in both guests has
no numeric exit and is excluded from all totals.

| Weighted corpus | Rust | Earlier | Selected |
| --- | ---: | ---: | ---: |
| Debugger cycles | 203,671,738 | 436,857,269 | 262,616,484 |
| Cycles relative to Rust | 1.000 | 2.145 | 1.289 |
| Instructions | 45,100,099 | 126,619,548 | 49,731,763 |
| ECALL instructions including exit | 190,883 | 300,222 | 259,842 |
| Peak observed stack in bytes | 1,328 | 4,224 | 4,160 |
| Peak touched guest pages in bytes | 24,576 | 24,576 | 24,576 |
| ELF bytes | 9,432 | 12,648 | 11,232 |

The 39.9% reduction covers all 4,105 successes and 8,788 rejections.
Each invocation took fewer cycles. Instruction counts rose in 1,483
early rejections. ECALL counts fell in the other 11,410 runs and were
unchanged on those early rejections. Observed stack fell in 1,989 runs
and stayed level elsewhere. No invocation touched more guest pages.
The remaining peak stack is 3.13 times the Rust peak.

## How to reproduce

Run the [normal checks](../README.md#reproduce) once. For the optional
two-compiler experiment, use a full Git clone and then run

```sh
./scripts/context-baseline.sh
```

The script takes the [previous project](https://github.com/CellScript-Labs/cellscript-session-kit/tree/bdfe15a7826ca306b795ebf244a256b33c04f640)
into a separate directory under `target/`, verifies that the guest source
is identical and runs the same instrumentation there. Each checkout uses
one pinned compiler. The script verifies both complete trace digests before
comparing each fixture, index, count, Rust trace and native exit.
The [previous](profile-before.json) and [current](profile.json) summaries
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
The [compiler implementation](https://github.com/CellScript-Labs/CellScript/blob/7934bf2cdd4f324ccecf14509ee28baea7f1cd21/docs/CELLSCRIPT_BYTE_ACCESS.md#reusing-transaction-reads)
checks the full tagged source, field and accessible interval. A short
range still runs the ordinary loop and can return on the first mismatch.
Counting Cells still probes the end of the source.

The following local trials used the same selection. Each row builds on
the preceding row except where a trial was removed. Only the two
published endpoints above are reproducible from the pinned commits.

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

Script prefetch alone added 11,204 ECALLs. The extra hot cache cost
48 stack bytes. The final version uses the existing cache allocation.
The intermediate 4,096-byte page increase disappeared in the selected
build. Trial deltas depend on their order and include code layout effects.

## Fixed Data2 paths

These 31 checks form a separate experiment. Total group cycles were
564,628 for Rust, 1,137,595 earlier and 625,269 with the selected compiler.
The native stack peak on these paths was 4,160 bytes in both builds.
Each pair below shows earlier → selected. The full [earlier](results-before.json)
and [selected](results.json) rows include Rust traces, fixture hashes
and whole-transaction cycles on success.

| Case | Exit | Rust cycles | Native cycles | Instructions | ECALLs | Stack B |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| owner | 0 | 8085 | 13392 → 8092 | 2942 → 705 | 9 → 8 | 2560 → 2560 |
| open | 0 | 17292 | 28975 → 18190 | 7387 → 2797 | 23 → 20 | 4128 → 4112 |
| capped | 0 | 20475 | 47600 → 22904 | 15456 → 4427 | 28 → 23 | 4160 → 4160 |
| short | 10 | 3591 | 4288 → 3994 | 110 → 121 | 2 → 2 | 2416 → 2416 |
| long | 10 | 3592 | 4288 → 3995 | 110 → 121 | 2 → 2 | 2416 → 2416 |
| missing | 11 | 7635 | 12590 → 10227 | 2367 → 1538 | 10 → 9 | 2560 → 2560 |
| second-young | 14 | 12569 | 23618 → 15842 | 6110 → 2587 | 17 → 16 | 4112 → 4112 |
| absolute | 14 | 10398 | 18752 → 11712 | 4909 → 1783 | 12 → 11 | 4112 → 4112 |
| above-limit | 12 | 20470 | 47551 → 22855 | 15433 → 4404 | 28 → 23 | 4160 → 4160 |
| capacity-overflow | 15 | 14763 | 24877 → 16077 | 6253 → 2708 | 19 → 16 | 4128 → 4112 |
| wrong-recipient | 13 | 18858 | 34566 → 20146 | 9926 → 3784 | 24 → 20 | 4160 → 4160 |
| split | 16 | 19100 | 33341 → 19128 | 9306 → 3266 | 24 → 20 | 4160 → 4160 |
| key-growth | 17 | 20412 | 45954 → 21730 | 14641 → 4081 | 28 → 22 | 4160 → 4160 |
| token-open | 0 | 19946 | 46963 → 22208 | 14951 → 4289 | 29 → 22 | 4160 → 4160 |
| token | 0 | 28554 | 79917 → 31082 | 28995 → 7019 | 39 → 29 | 4160 → 4160 |
| token-extension | 0 | 28554 | 79918 → 31084 | 28995 → 7020 | 39 → 29 | 4160 → 4160 |
| token-change-wide | 19 | 17418 | 39084 → 19848 | 11935 → 3611 | 25 → 20 | 4160 → 4160 |
| token-short | 19 | 10738 | 23689 → 12554 | 7149 → 2206 | 13 → 11 | 2560 → 2560 |
| token-above | 20 | 28554 | 79870 → 31035 | 28973 → 6997 | 39 → 29 | 4160 → 4160 |
| token-overflow | 15 | 13480 | 32973 → 17978 | 9958 → 3686 | 21 → 16 | 2624 → 2560 |
| token-second-foreign | 18 | 12455 | 30665 → 16504 | 9272 → 3197 | 19 → 15 | 2624 → 2560 |
| return | 0 | 13791 | 21326 → 13398 | 4930 → 1854 | 17 → 14 | 2608 → 2608 |
| return-open | 0 | 13592 | 21303 → 13375 | 4923 → 1847 | 17 → 14 | 2608 → 2608 |
| return-young | 21 | 7775 | 11495 → 8973 | 1960 → 1094 | 9 → 8 | 2608 → 2608 |
| return-fee | 24 | 13791 | 21298 → 13370 | 4916 → 1840 | 17 → 14 | 2608 → 2608 |
| return-wrong | 23 | 11646 | 15782 → 12099 | 2916 → 1685 | 14 → 12 | 2608 → 2608 |
| return-foreign | 22 | 8839 | 13719 → 10441 | 2891 → 1616 | 10 → 9 | 2576 → 2576 |
| return-token-open | 0 | 15676 | 36215 → 16377 | 11194 → 3075 | 22 → 15 | 2624 → 2608 |
| return-token-less | 23 | 15308 | 35623 → 16287 | 11137 → 3023 | 21 → 15 | 2624 → 2608 |
| return-token-16 | 0 | 72935 | 141322 → 85899 | 34727 → 15994 | 143 → 102 | 2624 → 2608 |
| return-16 | 0 | 54336 | 66641 → 57865 | 8785 → 6052 | 92 → 86 | 2608 → 2608 |
