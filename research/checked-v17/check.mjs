// SPDX-License-Identifier: MIT
import assert from 'node:assert/strict'
import { execFileSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const lab = fileURLToPath(new URL('.', import.meta.url))
const [compiler, source, output] = process.argv.slice(2)
const read = file => JSON.parse(readFileSync(file))
const sha = bytes => createHash('sha256').update(bytes).digest('hex')
const digest = value => sha(JSON.stringify(value, (_, field) =>
  field && typeof field === 'object' && !Array.isArray(field)
    ? Object.fromEntries(Object.entries(field).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
    : field))
const run = (...args) => execFileSync(compiler, args, { cwd: source, stdio: ['ignore', 'pipe', 'inherit'] })
const entries = read(join(lab, 'entries.json'))
assert(entries.length > 0)
assert.equal(new Set(entries.map(item => item.entry)).size, entries.length)
for (const expected of entries) {
  const { path, name, kind, entry } = expected
  assert(['action', 'lock'].includes(kind))
  const folder = join(output, entry)
  mkdirSync(folder, { recursive: true })
  for (const mode of ['compiled', 'independent']) {
    const elf = join(folder, mode + '.elf')
    const sdk = join(folder, mode)
    run('./' + path, '--entry-' + kind, name, '--target', 'riscv64-elf', '--target-profile', 'ckb',
      '--artifact-assurance', mode, '-o', elf)
    run('verify-artifact', elf, '--expect-target-profile', 'ckb', '--deny-fail-closed',
      '--verify-sources', '--artifact-assurance', mode)
    const code = readFileSync(elf)
    const meta = read(elf + '.meta.json')
    assert.equal(sha(code), expected.elf)
    assert.equal(code.length, expected.bytes)
    assert.equal(meta.metadata_schema_version, 82)
    assert.equal(meta.public_interface.version, 9)
    assert.equal(meta.runtime.proof_plan_soundness.issue_count, 0)
    assert.equal(meta.runtime.proof_plan_soundness.checked_records, expected.plans)
    assert.equal((meta.runtime.proof_plan ?? []).length, expected.plans)
    assert.equal(digest(meta.runtime.proof_plan ?? null), expected.proof)
    const rows = meta[kind + 's'].filter(item => item.name === name)
    assert.equal(rows.length, 1)
    const row = rows[0]
    assert.equal(digest(row.effects), expected.effects)
    assert.equal(digest(row.ckb_runtime_accesses ?? null), expected.selectors)
    run('gen-builder', '--target', 'typescript', '--metadata', elf + '.meta.json', '-o', sdk)
    const manifest = read(join(sdk, 'cellscript-builder-manifest.json'))
    assert.equal(manifest.artifact_hash, meta.artifact_hash)
    assert.equal(manifest.verified_bundle_id, meta.verified_artifact.verified_bundle_id ?? null)
    const endpoint = manifest[kind + 's'].find(item => item.name === name)
    if (kind === 'lock') assert.deepEqual(endpoint.effects, row.effects)
    else assert.deepEqual(endpoint.runtime_accesses, row.ckb_runtime_accesses)
    const result = execFileSync('npm', ['test'], { cwd: sdk, encoding: 'utf8' })
    const count = key => Number(result.match(new RegExp('^# ' + key + ' ([0-9]+)$', 'm'))?.[1])
    assert.deepEqual([count('pass'), count('fail'), count('skipped')], expected.tests)
    console.log(entry, mode, expected.elf, expected.plans, 'proof records', count('pass'), 'SDK tests passed')
  }
  assert.deepEqual(readFileSync(join(folder, 'compiled.elf')), readFileSync(join(folder, 'independent.elf')))
  for (const ext of ['.elf', '.elf.meta.json']) copyFileSync(join(folder, 'compiled' + ext), join(output, entry + ext))
}
