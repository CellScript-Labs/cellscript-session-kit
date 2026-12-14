# Replaying signed mixed sessions

Use the [compiler SHA](compiler.rev) shared with the root and
[SDK SHA](sdk.rev). Starting at the repository root after installing the
prerequisites in [the README](../../README.md), run

```sh
./research/admission/replay.sh
```

The script verifies both dependency revisions and checks the
frozen package, generates TypeScript builders, compares the resulting
[evidence](evidence.json) and replays the [signed transactions](../../docs/signed.json).
The checked package and the paired suite emit the same 12,648 bytes.
The [earlier receipt](signed.json) records a separate compiler study.
Both assurance
modes reconstructed all five eligible transactions byte for byte.
The inventory includes only executing native groups. Mixed transactions
also execute the external Rust Lock and secp where applicable.

The builder records complete slots, including an empty placeholder, opaque
old Lock data and an extra witness signed by secp. Writer assignments
describe this builder alone. A changed slot with a stale commitment,
a displaced role, switched dependency order and mismatched assurance
identities are negative controls where applicable. Archived replay separately
checks the secp preimage. A checked bundle alone cannot attest a signature.

Run `./scripts/node.sh --admission` after replay to generate a new local
deployment. No checked artifact is attributed to the seven external-only
transactions.
