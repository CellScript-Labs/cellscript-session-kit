// SPDX-License-Identifier: MIT
// Fold duplicate debugger invocations only after complete group identity checks.
import { readFileSync, writeFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import assert from 'node:assert/strict'

const read = file => readFileSync(file, 'utf8')
const hash = bytes => createHash('sha256').update(bytes).digest('hex')
const observations = JSON.parse(read('target/observations.json'))
const raw = read('target/paired/profile.ndjson')
const rows = raw.trim().split('\n').map(JSON.parse)
const ids = []
const seen = new Set()
const byExit = {}
const all = {}
for (const row of rows) {
  const key = row.fixture + '/' + row.index
  assert(!seen.has(key))
  seen.add(key)
  assert(row.count > 0 && Number.isSafeInteger(row.count))
  assert.equal(row.rust.exit, row.native.exit)
  // The paired deployment preserves the reference dep and appends one
  // packed CellDep (32-byte hash, 4-byte index, 1-byte dependency kind).
  assert(Number.isSafeInteger(row.rust.tx_bytes) && row.rust.tx_bytes > 0)
  assert.equal(row.native.tx_bytes, row.rust.tx_bytes + 37)
  for (const field of ['witness_vector_bytes', 'witness_payload_bytes']) {
    assert(Number.isSafeInteger(row.rust[field]) && row.rust[field] >= 0)
    assert.equal(row.native[field], row.rust[field])
  }
  for (let i = 0; i < row.count; i++) ids.push(key)
  for (const group of [all, byExit[row.rust.exit] ??= {}]) {
    group.count = (group.count ?? 0) + row.count
    for (const side of ['rust', 'native']) {
      const m = row[side]
      assert.equal(Object.values(m.syscalls).reduce((a, b) => a + b, 0), m.syscall_count)
      const total = group[side] ??= {}
      for (const name of ['cycles', 'tx_bytes', 'witness_vector_bytes', 'witness_payload_bytes', 'instructions', 'syscall_count', 'synchronous_syscall_cycles']) {
        total[name] = (total[name] ?? 0) + m[name] * row.count
      }
      for (const name of ['stack_bytes', 'touched_bytes']) total[name] = Math.max(total[name] ?? 0, m[name])
      for (const name of ['tx_bytes', 'witness_vector_bytes', 'witness_payload_bytes', 'cycles', 'instructions', 'syscall_count']) {
        total['max_' + name] = Math.max(total['max_' + name] ?? 0, m[name])
      }
      const calls = total.syscalls ??= {}
      for (const [id, n] of Object.entries(m.syscalls)) calls[id] = (calls[id] ?? 0) + n * row.count
    }
  }
}
assert.equal(seen.size, observations.distinct_fixture_and_index)
assert.equal(all.count, observations.measured)
assert.equal(hash(ids.sort().join('\n')), observations.selection_sha256)
assert.equal(all.rust.cycles, observations.cumulative_debugger_cycles.rust)
assert.equal(all.native.cycles, observations.cumulative_debugger_cycles.cellscript)
for (const [code, group] of Object.entries(byExit)) {
  assert.equal(group.count, observations.by_exit_pair[code + '/' + code])
}
const report = {
  selection_sha256: observations.selection_sha256,
  profile_sha256: hash(raw),
  elf_sha256: hash(readFileSync('target/artifacts/session-lock.elf')),
  all,
  by_exit: byExit
}
writeFileSync('target/profile.json', JSON.stringify(report, null, 2) + '\n')
