// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
const read = file => readFileSync(file, 'utf8')
function load(dir) {
  const report = JSON.parse(read(dir + '/evidence.json'))
  assert.equal(report.compiler, read(dir + '/compiler.rev').trim())
  const signed = readFileSync(dir + '/signed.json')
  assert.equal(report.signed_sha256, '0x' + createHash('sha256').update(signed).digest('hex'))
  return report
}
const [old, current] = process.argv.slice(2).map(load)
assert.notEqual(current.compiler, old.compiler)
assert.notEqual(current.deployment, old.deployment)
for (const k of ['public_compiler', 'network', 'sdk', 'source_sha256']) assert.deepEqual(current[k], old[k], k)
function entries(r) {
  const a = r.artifacts ?? r.entries ?? r
  return a.elf_sha256 ? {entry: a} : a
}
const before = entries(old)
const after = entries(current)
assert.deepEqual(Object.keys(after), Object.keys(before))
const programs = Object.entries(after).map(([name, row]) => {
  const prior = before[name]
  for (const k of ['effects', 'proof_records', 'source_sha256', 'public_sha256']) {
    assert.deepEqual(row[k], prior[k], name + '/' + k)
  }
  assert.equal(row.strict_issues, 0)
  assert.equal(prior.strict_issues, 0)
  return {name, previous_bytes: prior.elf_bytes, current_bytes: row.elf_bytes,
    delta: row.elf_bytes - prior.elf_bytes, same_elf: row.elf_sha256 === prior.elf_sha256,
    proof_records: row.proof_records}
})
assert.ok(programs.some(x => !x.same_elf))
assert.equal(current.steps.length, old.steps.length)
let admitted = 0
for (const [i, step] of current.steps.entries()) {
  const prior = old.steps[i]
  for (const k of ['trial', 'transaction', 'mode', 'operation', 'transition', 'node_status', 'bytes', 'witness_bytes','native_groups','has_external_type']) {
    assert.deepEqual(step[k], prior[k], i + '/' + k)
  }
  assert.ok(Number.isSafeInteger(step.bytes) && step.bytes > 0)
  assert.ok(step.tx_hash && step.signed_sha256)
  assert.notEqual(step.tx_hash, prior.tx_hash)
  assert.notEqual(step.signed_sha256, prior.signed_sha256)
  assert.equal(typeof step.developer.admitted, 'boolean')
  assert.equal(step.architect.admitted, step.developer.admitted)
  for (const mode of ['developer','architect']) {
    for (const key of ['admitted','reason','assurance','fee_shannons']) {
      assert.deepEqual(step[mode][key], prior[mode][key], i + '/' + mode + '/' + key)
    }
  }
  if (step.developer.admitted) admitted++
}
assert.ok(admitted > 0)
console.log(JSON.stringify({programs, transactions: current.steps.length, admitted_per_mode: admitted,
  outside_admission: current.steps.length - admitted}, null, 2))
