# Edition 2027 authoring migration

This directory freezes a separate comparison for session-kit. The original checkout and its signed history remain available at [the control revision](https://github.com/CellScript-Labs/cellscript-session-kit/tree/e80427bcad46dcb7eec312311077d1a578a7935e). The source in this directory targets authoring v16.

The selected entries use explicit exports on the new source contract. The existing protocol encodings remain fixed. The isolated source set includes local manifests and locks where required.

## Build evidence

The control uses compiler [`281689b63`](https://github.com/CellScript-Labs/CellScript/commit/281689b635185c3b939cc960f8def00fcff739cb) and the candidate uses [`18c3c0e67`](https://github.com/CellScript-Labs/CellScript/commit/18c3c0e67ca2eb4b05842046881e6c5d0d23927c). Both use the CKB profile and RISC-V ELF output. The comparison selected each action or lock explicitly, denied fail-closed executable features, checked strict ProofPlan soundness and ran the standalone artifact checker. The candidate covers 57 ProofPlan records with zero strict issues. EffectFacts matched for every selected entry. 1 of 1 ELF digests matched.

| Source | Entry | Control bytes | Candidate bytes | ProofPlan records | Identical ELF |
| --- | --- | ---: | ---: | ---: | --- |
| `src/session.cell` | lock `session` | 11552 | 11552 | 57 | yes |

The [entry records](entries.json) include SHA-256 digests of the ELF, the selected structured effects and the runtime proof list. The latter two use compact JSON with sorted object keys. A missing proof list hashes as JSON null. Frame rows give the symbol and declared frame size in bytes. They cannot establish peak stack usage.

## Reproduction

Build the compiler at the exact commit in [compiler.rev](compiler.rev) with its pinned Rust toolchain and the required sibling CKB SDK checkout. Run these commands from this directory with Node 22 and an absolute path to the resulting binary.

```sh
export CELLC=/absolute/path/to/target/debug/cellc
node verify.mjs
```

The replay checks the candidate ELF digests, entry effects, proof digests and counts, metadata and interface versions, and independent artifact verification. Use [source.rev](source.rev) for the control checkout and the same entry coordinates with the control compiler. The strict issue counts in the archive come from the native compiler API. The CLI replay checks the emitted proof records and their digests.

## Evidence boundary

These checks cover only the listed entries and fixtures. A new package interface, claim contract, sidecar or compiler pin requires independent review even when the ELF matches. Resolve transaction OutPoints, read and write sets, and application identities before scheduling. Missing evidence requires serial execution. Production equivalence and deployment approval remain open.

## Signed node follow-up

[Local deployment and receipt replay](signed/) cover a separate run with these sources. The original measurements retain their stated scope.
