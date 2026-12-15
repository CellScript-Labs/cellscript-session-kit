// SPDX-License-Identifier: MIT
// Compare the complete two debugger runs before reporting a performance change.
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'

const [before, after = 'target/paired/profile.ndjson', summary = 'docs/profile-before.json'] = process.argv.slice(2)
const load = (path, summary) => {
  const raw = readFileSync(path, 'utf8')
  const expected = JSON.parse(readFileSync(summary))
  assert.equal(createHash('sha256').update(raw).digest('hex'), expected.profile_sha256)
  return raw.trim().split('\n').map(JSON.parse)
}
const baseline = load(before, summary)
const current = load(after, 'docs/profile.json')
assert.equal(current.length, baseline.length)
const changes = {}
for (const [i, row] of current.entries()) {
  const { native: old, ...previous } = baseline[i]
  const { native, ...same } = row
  // The old profiler did not serialize the three byte counts.
  const { tx_bytes, witness_vector_bytes, witness_payload_bytes, ...rust } = same.rust
  assert.equal(native.tx_bytes, tx_bytes + 37)
  assert.equal(native.witness_vector_bytes, witness_vector_bytes)
  assert.equal(native.witness_payload_bytes, witness_payload_bytes)
  assert.deepEqual({ ...same, rust }, previous)
  assert.equal(native.exit, old.exit)
  assert.equal(native.exit, same.rust.exit)
  for (const key of ['cycles', 'instructions', 'syscall_count', 'stack_bytes', 'touched_bytes']) {
    const totals = changes[key] ??= { lower: 0, equal: 0, higher: 0 }
    const direction = Math.sign(native[key] - old[key])
    totals[['lower', 'equal', 'higher'][1 + direction]] += same.count
  }
}
console.table(changes)
assert.equal(changes.cycles.lower, 12893)
assert.equal(changes.touched_bytes.higher, 0)
assert.equal(changes.syscall_count.higher, 0)
assert.equal(changes.stack_bytes.higher, 0)
if (summary === 'docs/profile-prefix.json') {
  assert.equal(changes.stack_bytes.lower, 12893)
  assert.equal(changes.syscall_count.lower, 11410)
}
