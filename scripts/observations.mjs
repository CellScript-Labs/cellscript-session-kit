// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { createHash } from 'node:crypto'

const root = process.argv[2] ?? 'target/paired'
const rows = readFileSync(root + '/observations.ndjson', 'utf8').trim().split('\n').map(x => JSON.parse(x))
const id = r => r.fixture + '/' + r.index
const sha = text => createHash('sha256').update(text).digest('hex')
const histogram = key => {
  const count = {}
  for (const row of executions) {
    const label = key(row)
    count[label] = (count[label] ?? 0) + 1
  }
  return Object.fromEntries(Object.entries(count).sort(([a], [b]) => a.localeCompare(b, 'en')))
}

const executions = rows.filter(r => r.hash_type !== 'data')
const faults = rows.filter(r => r.hash_type === 'data')
assert.equal(faults.length, 1)
for (const row of faults) {
  assert.equal(row.rust.code, null)
  assert.equal(row.native.code, null)
  const lines = readFileSync(root + '/' + row.fixture + '-' + row.index + '.log', 'utf8')
  assert.equal(lines.match(/memory error: write on executable page/g)?.length, 2)
}
const seen = new Map()
for (const row of executions) {
  assert(['data1', 'data2'].includes(row.hash_type))
  for (const vm of [row.rust, row.native]) {
    assert(Number.isInteger(vm.code) && vm.code >= -128 && vm.code < 128)
    assert(Number.isInteger(vm.cycles) && vm.cycles > 0)
    assert.equal(vm.status === 0, vm.code === 0)
  }
  assert.equal(row.rust.code === 0, row.native.code === 0, id(row))
  if (seen.has(id(row))) assert.deepEqual(row, seen.get(id(row)))
  seen.set(id(row), row)
}
const sum = side => executions.reduce((s, r) => s + r[side].cycles, 0)
const stats = {
  total_invocations: rows.length,
  vm0_faults: faults.length,
  measured: executions.length,
  distinct_fixture_and_index: seen.size,
  selection_sha256: sha(executions.map(id).sort().join('\n')),
  observation_sha256: sha(executions.map(x => JSON.stringify(x)).sort().join('\n')),
  accepted: executions.filter(x => x.rust.code === 0).length,
  rejected: executions.filter(x => x.rust.code !== 0).length,
  differing_exit: executions.filter(x => x.rust.code !== x.native.code).length,
  by_exit_pair: histogram(row => row.rust.code + '/' + row.native.code),
  by_hash_type: histogram(row => row.hash_type),
  by_args_length: histogram(row => row.args_bytes),
  cumulative_debugger_cycles: {rust: sum('rust'), cellscript: sum('native')}
}
writeFileSync('target/observations.json', JSON.stringify(stats, null, 2) + '\n')
console.log(stats.measured, 'paired executions,', seen.size, 'distinct fixture and group index pairs')
