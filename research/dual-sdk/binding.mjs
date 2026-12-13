// SPDX-License-Identifier: MIT
// Run inside the disposable source archive with Node 22.
import {strict as assert} from 'node:assert'
import {createHash} from 'node:crypto'
import {readFileSync, writeFileSync} from 'node:fs'

import {resolve} from 'node:path'
import {execFileSync} from 'node:child_process'

const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const digest = data => sha(JSON.stringify(data, (_, v) =>
  v && typeof v === 'object' && !Array.isArray(v)
    ? Object.fromEntries(Object.entries(v).sort(([a],[b]) => a < b ? -1 : a > b ? 1 : 0)) : v))
const manifest = JSON.parse(readFileSync('research/authoring-v16/entries.json'))
const root = 'target/admission-review'
for (const [id, label] of [
  ["src_session.cell-session","session-lock"]
]) {
  const base = root
  const entry = manifest.find(item => item.entry === id)
  assert(entry)
  const {kind, name, after} = entry
  const bytes = readFileSync(root + '/' + label + '.elf')
  assert.equal(bytes.length, after.bytes)
  assert.equal(sha(bytes), after.sha)
  for (const mode of ['developer', 'architect']) {
    const file = label + (mode === 'developer' ? '.ordinary.json' : '.json')
    const meta = JSON.parse(readFileSync(base + '/' + file))
    assert.equal(meta.metadata_schema_version, 81)
    assert.equal(meta.public_interface.version, 9)
    const selected = meta[kind + 's'].filter(value => value.name === name)
    assert.equal(selected.length, 1)
    assert.equal(digest(selected[0].effects), after.facts)
    assert.equal(meta.runtime.proof_plan.length, after.plans)
    assert.equal(digest(meta.runtime.proof_plan), after.plan)
    assert.equal(meta.runtime.proof_plan_soundness.issue_count, 0)
    assert.deepEqual(meta.runtime.fail_closed_runtime_features ?? [], [])
    const sdk = resolve(base, label + '-' + mode + '-sdk')
    const builder = JSON.parse(readFileSync(sdk + '/cellscript-builder-manifest.json'))
    for (const field of ['artifact_hash', 'interface_hash', 'typed_semantics_hash', 'source_hash']) {
      assert(meta[field])
      assert.equal(builder[field], meta[field])
    }
    const entries = builder.entry_witness_contract.entries
    assert.equal(entries.filter(e => e.kind === kind && e.name === name).length, 1)
    const test = readFileSync(sdk + '/test/builder.test.mjs', 'utf8')
    assert(test.includes('../dist/index.js'))
    writeFileSync(sdk + '/test/source.test.mjs', test.replace('../dist/index.js','../src/index.ts'))
    const result = execFileSync(process.execPath, ['test/source.test.mjs'], {cwd:sdk, encoding:'utf8'})
    assert.match(result, /# pass [1-9]/)
  }
  console.log(id, after.plans, 'checked plan records, exact ELF and effects in both modes')
}
