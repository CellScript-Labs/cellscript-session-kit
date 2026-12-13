# Local signing on authoring v16

The Rust, CellScript and mixed groups each exercise creation, spending,
the deadline and reclamation. The recorded Rust Lock digest stays
fixed. The new program is selected in the research harness.

The [receipt](signed.json) covers 13 unique committed transaction hashes
and 19 matched rejections. Counts include deployment and setup
transactions recorded with a committed status. Each file is counted
separately. Only explicit rejection records with a matching expectation
are included.

## Reproduction

Use a full clone with the [source revision](source.rev) available.
Build `cellc` at [this compiler revision](compiler.rev) in a separate
CellScript checkout. The pinned repository dependencies supply the Rust test harness.
The program under test is compiled with the separate compiler.

Use Node 22.18 or later and install the reference build prerequisites
from the repository README. Run from the repository root.

```sh
./scripts/prepare.sh --node
./scripts/check.sh
export CELLC=/absolute/path/to/cellc
research/authoring-v16/signed/replay.sh
```

The default mode checks the [receipt hashes](receipts.sha256), rebuilds
the programs, requires independent artifact verification and checks the
[program digests](programs.sha256) in a disposable source tree.
The reference binaries come from the preparation commands above.
To reuse a prepared build, set `REFERENCE_DIR` to its absolute `target/` path.

To run a new trial, build CKB at [the node pin](../../../node/ckb.rev)
using the [local driver](../../../scripts/node.sh) as a reference.
Set `CKB_BIN` to the binary's absolute path and append `--fresh` to the
replay command. It starts an isolated integration chain and checks
the new receipts. The script prints the output directory. Fresh keys,
contracts and transaction hashes may differ.

The archived node was CKB 0.207.0 at `f7fa44367`. The trial covers the
listed paths. Protocol equivalence, a complete SDK migration and
production deployment remain open.
