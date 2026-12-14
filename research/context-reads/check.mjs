// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { createHash } from 'node:crypto'
import { join } from 'node:path'

const [reference, trial, revision] = process.argv.slice(2)
const load = path => JSON.parse(readFileSync(path))
const prior = load(join(reference, 'research/admission/evidence.json'))
const before = load(join(reference, 'docs/signed.json'))
const signed = load(join(trial, 'signed.json'))
const current = load(join(trial, 'evidence.json'))
assert.equal(current.compiler, revision)
for (const field of ['sdk', 'public_compiler', 'source_sha256', 'network', 'artifacts']) {
  assert.deepEqual(current[field], prior[field], field)
}
assert.equal(current.artifacts.elf_bytes, 11112)
assert.equal(current.artifacts.strict_issues, 0)
assert.equal(current.artifacts.proof_records, 87)
assert.equal(current.artifacts.same_elf, true)
assert.notEqual(current.deployment, prior.deployment)
assert.equal(current.deployment, signed.run.deployment.tx_hash)
assert.equal(current.signed_sha256, '0x' + createHash('sha256').update(readFileSync(join(trial, 'signed.json'))).digest('hex'))
assert.equal(signed.revision, before.revision)
assert.equal(signed.binary_sha256, before.binary_sha256)
assert.deepEqual(signed.network, before.network)
assert.equal(current.steps.length, 12)
const seen = new Set()
let approvals = 0
let refusals = 0
for (const name of ['rust', 'cellscript', 'mixed']) {
  const actual = signed.run.trials[name]
  const old = before.run.trials[name]
  const controls = rows => rows.map(({label, expected}) => ({label, expected}))
  assert.deepEqual(controls(actual.rejections), controls(old.rejections))
  for (const row of actual.rejections) {
    assert.equal(row.status, 'rejected')
    assert.equal(row.matched_expected, true)
    refusals++
  }
  for (const op of ['creation', 'spend', 'reclaimed', 'deadline']) {
    const step = current.steps.find(x => x.trial === name && x.operation === op)
    const tx = actual[op]
    assert.equal(step.node_status, 'committed')
    assert.equal(step.tx_hash, tx.tx_hash)
    assert.notEqual(tx.tx_hash, old[op].tx_hash)
    seen.add(step.tx_hash)
    const native = (name === 'cellscript' && op !== 'creation') ||
      (name === 'mixed' && (op === 'spend' || op === 'reclaimed'))
    assert.equal(step.native_groups, Number(native))
    for (const mode of ['developer', 'architect']) assert.equal(step[mode].admitted, native)
    if (native) {
      assert.equal(step.developer.assurance, 'compiled-source')
      assert.equal(step.architect.assurance, 'independent')
      assert.deepEqual(step.architect.groups, step.developer.groups)
      assert.equal(step.architect.groups.length, 1)
      assert.equal(step.architect.fee_shannons, step.developer.fee_shannons)
      approvals++
    } else {
      assert.equal(step.developer.reason, 'ProtocolBundle must contain between 1 and 64 artifacts')
      assert.equal(step.architect.reason, step.developer.reason)
    }
  }
}
assert.equal(seen.size, 12)
assert.equal(approvals, 5)
assert.equal(refusals, 19)
console.log('Both modes checked 5 native spends and excluded 7 external transactions. All 19 refusal expectations matched.')
