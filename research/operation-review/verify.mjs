// SPDX-License-Identifier: MIT
// Replay the exact native entries. No signing authority follows from compilation.
import assert from 'node:assert/strict'
import {execFileSync} from 'node:child_process'
import {createHash} from 'node:crypto'
import {readFileSync, mkdirSync, mkdtempSync, rmSync} from 'node:fs'
import {dirname, join, resolve} from 'node:path'
import {fileURLToPath} from 'node:url'

const lab = dirname(fileURLToPath(import.meta.url))
const repo = resolve(lab, '../..')
const compiler = resolve(process.env.CELLC ?? 'cellc')
const sha = data => createHash('sha256').update(data).digest('hex')
const digest = x => sha(JSON.stringify(x ?? null, (_,v) =>
  v && typeof v === 'object' && !Array.isArray(v)
    ? Object.fromEntries(Object.entries(v).sort(([a],[b]) => a < b ? -1 : a > b ? 1 : 0))
    : v))
const read = file => JSON.parse(readFileSync(file, 'utf8'))
const run = (cwd, file, ...args) => execFileSync(file, args, {
  cwd, encoding:'utf8', maxBuffer:64*1024*1024, stdio:['ignore','pipe','inherit'],
})
const c = (...args) => run(join(base,'source'),compiler,...args)
const base = join(repo,'research/authoring-v16')
const entries = read(join(base,'entries.json'))
const tag = 'cellscript-raw-without-cell-deps-blake2b-256-v1'
const records = []
const target = join(repo,'target')
mkdirSync(target, {recursive:true})
const tmp = mkdtempSync(join(target,'operation-review.'))
try {
  const contract = JSON.parse(c('language-contract','--json'))
  assert.equal(contract.source_semantics,'cellscript-source-semantics-2027-0.33-authoring-v16')
  for (const {path,kind,name,entry,after} of entries) {
    assert(['action','lock'].includes(kind))
    const dest = join(tmp,String(records.length))
    mkdirSync(dest)
    const roles = []
    for (const mode of ['compiled','independent']) {
      const elf = join(dest,mode+'.elf')
      c('./'+path,'--entry-'+kind,name,'--target','riscv64-elf','--target-profile','ckb',
        '--artifact-assurance',mode,'-o',elf)
      if (mode === 'independent') c('verify-artifact',elf)
      const bytes = readFileSync(elf)
      const meta = read(elf+'.meta.json')
      const selected = meta[kind+'s'].filter(row=>row.name===name)
      assert.equal(selected.length,1)
      assert.equal(meta.metadata_schema_version,81)
      assert.equal(meta.public_interface.version,9)
      assert.equal(digest(selected[0].effects),after.facts)
      const {proof_plan:plan,proof_plan_soundness:sound,signing_transcripts:sites=[]} = meta.runtime
      const raw = sites.filter(s=>s.kind==='raw-without-cell-deps')
      assert(sites.every(s=>s.kind==='packed'||s.kind==='raw-without-cell-deps'))
      assert(raw.every(s=>s.profile===tag))
      assert.equal((plan??[]).filter(p=>p.feature===tag).length,raw.length)
      assert.equal(digest(plan?.filter(p=>p.feature!==tag)),after.plan)
      assert.equal((plan??[]).length,after.plans+raw.length)
      assert.equal(sound.issue_count,0)
      assert.deepEqual(meta.runtime.fail_closed_runtime_features??[],[])
      const sdk = join(dest,mode)
      c('gen-builder','--target','typescript','--metadata',elf+'.meta.json','-o',sdk)
      const m = read(join(sdk,'cellscript-builder-manifest.json'))
      assert.equal(Boolean(m.verified_bundle_id),mode==='independent')
      assert.deepEqual(m.signing_transcripts??[],sites)
      const projection = {}
      for (const key of ['artifact_hash','interface_hash','runtime_abi_hash','typed_semantics_hash',
        'signing_message_domains','locks','cell_data_codec_manifest','transaction_view_handles',
        'entry_witness_contract','actions']) {
        assert(Object.hasOwn(m,key),key)
        projection[key] = m[key]
      }
      const log = run(sdk,'npm','test')
      const passed = Number(log.match(/^# pass (\d+)/m)?.[1])
      const skipped = Number(log.match(/^# skipped (\d+)/m)?.[1])
      assert(passed>0 && skipped>=0)
      roles.push({bytes,projection,sites,plans:plan?.length??0,plan:digest(plan),passed,skipped})
    }
    assert.deepEqual(roles[0],roles[1],entry)
    const {bytes,projection,sites,plans,plan,passed,skipped} = roles[0]
    records.push({entry,sha256:sha(bytes),bytes:bytes.length,artifact:projection.artifact_hash,
      sameAsMigration:sha(bytes)===after.sha,bytesDelta:bytes.length-after.bytes,
      plans,plan,sites,passed,skipped})
  }
  assert(records.length>0)
  assert.deepEqual(records,read(join(lab,'records.json')))
  console.log(records.length,'entries verified in both modes')
} finally {
  rmSync(tmp,{recursive:true,force:true})
}
