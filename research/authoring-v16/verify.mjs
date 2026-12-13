// SPDX-License-Identifier: MIT
// Run with Node 22 and the cellc binary built at compiler.rev.
import {strict as assert} from 'node:assert';
import {execFileSync} from 'node:child_process';
import {createHash} from 'node:crypto';
import {mkdirSync, readFileSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const lab = dirname(fileURLToPath(import.meta.url));
const source = join(lab, 'source');
const out = resolve(process.env.ARTIFACT_DIR ?? join(lab, '../../target/authoring-v16'));
const compiler = resolve(process.env.CELLC ?? process.argv[2] ?? 'cellc');
const run = (...args) => execFileSync(compiler, args, {
  cwd: source, encoding: 'utf8', maxBuffer: 64*1024*1024, stdio: ['ignore','pipe','inherit'],
});
const read = path => JSON.parse(readFileSync(path, 'utf8'));
const sha = data => createHash('sha256').update(data).digest('hex');
const digest = object => sha(JSON.stringify(object ?? null, (_, value) =>
  value && typeof value === 'object' && !Array.isArray(value)
    ? Object.fromEntries(Object.entries(value).sort(([a],[b]) => a < b ? -1 : a > b ? 1 : 0))
    : value));
const entries = read(join(lab, 'entries.json'));
assert(entries.length);
assert.equal(JSON.parse(run('language-contract', '--json')).source_semantics,
  'cellscript-source-semantics-2027-0.33-authoring-v16');
mkdirSync(out, {recursive: true});
for (const {path,kind,name,entry,after} of entries) {
  assert(['action', 'lock'].includes(kind));
  const file = join(out, entry + '.elf');
  run('./' + path, '--entry-' + kind, name, '--target', 'riscv64-elf', '--target-profile', 'ckb',
    '--artifact-assurance', 'independent', '-o', file);
  run('verify-artifact', file);
  const meta = read(file + '.meta.json');
  const bytes = readFileSync(file);
  const selected = meta[kind + 's'].filter(row => row.name === name);
  assert.equal(selected.length, 1);
  assert.equal(meta.metadata_schema_version, 81);
  assert.equal(meta.public_interface.version, 9);
  assert.equal(bytes.length, after.bytes);
  assert.equal(sha(bytes), after.sha);
  assert.equal(digest(selected[0].effects), after.facts);
  assert.equal((meta.runtime.proof_plan ?? []).length, after.plans);
  assert.equal(digest(meta.runtime.proof_plan), after.plan);
  assert.equal(meta.runtime.proof_plan_soundness.issue_count, 0);
  assert.deepEqual(meta.runtime.fail_closed_runtime_features ?? [], []);
  console.log(entry, bytes.length, after.sha);
}
