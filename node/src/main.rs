// SPDX-License-Identifier: MIT
//! Isolated local CKB transactions. Shared signing and node helpers adapted
//! from the MIT CellScript iCKB research harness, see NOTICE.md.
use anyhow::{Context, Result, bail, ensure};
use cellscript_tools::ckb_devnet::*;
use ckb_types::{bytes::Bytes, packed, prelude::*};
use secp256k1::{Message, Secp256k1, SecretKey};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command, thread, time::Duration};

fn user() -> Result<(SecretKey, Value)> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes)?;
    let key = SecretKey::from_byte_array(&bytes)?;
    let pk = key.public_key(&Secp256k1::new()).serialize();
    let lock = json!({"code_hash":SECP,"hash_type":"data","args":hex0x(&ckb_hash(&pk)[..20])});
    Ok((key, lock))
}

fn witness(signature: &[u8]) -> Vec<u8> {
    packed::WitnessArgs::new_builder().lock(Some(Bytes::copy_from_slice(signature)).pack()).build().as_slice().to_vec()
}

// Each signed transaction has one secp input at index zero. Only extra slots follow the group preimage.
fn sign(tx: &mut Value, index: usize, key: &SecretKey) -> Result<()> {
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    ensure!(!rpc.inputs.is_empty() && !rpc.witnesses.is_empty() && index == 0);
    let packed: packed::Transaction = rpc.into();
    let empty = witness(&[0; 65]);
    let mut preimage = packed.calc_tx_hash().as_slice().to_vec();
    preimage.extend((empty.len() as u64).to_le_bytes());
    preimage.extend(empty);
    for slot in packed.witnesses().into_iter().skip(packed.raw().inputs().len()) {
        let raw = slot.raw_data();
        preimage.extend((raw.len() as u64).to_le_bytes());
        preimage.extend(raw);
    }
    let message = Message::from_digest(ckb_hash(&preimage));
    let (id, bytes) = Secp256k1::new().sign_ecdsa_recoverable(&message, key).serialize_compact();
    let mut sig = bytes.to_vec();
    sig.push(i32::from(id) as u8);
    tx["witnesses"][index] = json!(hex0x(&witness(&sig)));
    Ok(())
}

fn output(capacity: u64, lock: &Value) -> Value {
    json!({"capacity":format!("0x{capacity:x}"), "lock":lock,"type":null})
}

fn input(tx: &Value, index: u64) -> Value {
    json!({"tx_hash":tx["tx_hash"],"index":index})
}

fn build(inputs: &[Value], outputs: Vec<Value>, deps: Vec<Value>) -> Result<Value> {
    let data = vec!["0x".into(); outputs.len()];
    transaction(inputs, outputs, data, deps, vec!["0x".into(); inputs.len()], vec![])
}

fn commit(net: &CkbDevnet, tx: &Value, label: &str) -> Result<Value> {
    let dry = net.dry_run(tx).with_context(|| format!("dry run {label}"))?;
    ensure!(dry["cycles"].is_string(), "missing cycles {dry}");
    net.wait_tx_pool_tip(label)?;
    let hash = net.rpc("send_transaction", vec![tx.clone()]).with_context(|| format!("submit {label}"))?;
    let rpc: ckb_jsonrpc_types::Transaction = serde_json::from_value(tx.clone())?;
    let packed: packed::Transaction = rpc.into();
    ensure!(hash == hex0x(packed.calc_tx_hash().as_slice()), "transaction hash mismatch");
    for _ in 0..80 {
        let status = net.rpc("get_transaction", vec![hash.clone()])?;
        let state = &status["tx_status"];
        ensure!(state["status"] != "rejected", "{label}: {state}");
        if state["status"] == "committed" {
            net.wait_tx_pool_tip(label)?;
            ensure!(status["transaction"]["witnesses"] == tx["witnesses"], "committed witnesses differ");
            let hash = hash.as_str().context("transaction hash")?;
            for (i, expected) in tx["outputs"].as_array().context("outputs")?.iter().enumerate() {
                let live = net.wait_live_cell(hash, i as u64)?;
                ensure!(live["cell"]["output"] == *expected);
                ensure!(live["cell"]["data"]["content"] == tx["outputs_data"][i]);
            }
            for inp in tx["inputs"].as_array().context("inputs")? {
                let prev = net.rpc("get_live_cell", vec![inp["previous_output"].clone(), json!(false)])?;
                ensure!(prev["status"] != "live");
            }
            eprintln!("{label}: {hash} {}", dry["cycles"]);
            let block = net.get_block(state["block_hash"].as_str().context("block hash")?)?;
            let txs = block["transactions"].as_array().context("transactions")?;
            ensure!(txs.len() == 2 && txs[1]["hash"] == hash);
            return Ok(json!({"tx_hash":hash, "status":state, "cycles":dry["cycles"], "tx":tx,
                "header":block["header"],"cellbase":txs[0]}));
        }
        net.rpc("generate_block", vec![])?;
        thread::sleep(Duration::from_millis(60));
    }
    bail!("{label} did not commit")
}

const SECP: &str = "0x709f3fda12f561cfacf92273c57a98fede188a3f1a59b1f888d113f9cce08649";

const STAKE: u64 = 600 * SHANNONS;
const LIMIT: u64 = 100 * SHANNONS;
const MODES: [(&str, &[usize]); 3] = [("rust", &[0]), ("cellscript", &[1]), ("mixed", &[0, 1])];

fn binaries(root: &Path, research: bool) -> Result<Vec<Vec<u8>>> {
    let rust = fs::read(root.join("target/rust-lock"))?;
    ensure!(sha256_hex(&rust) == "0xb94dbe5e8c28c5cb16bbff73e77991799210162263b67d332eaa99365c969edb");
    let (elf, meta) = if research {
        ("target/admission-review/session-lock.elf", "target/admission-review/compiled.json")
    } else {
        ("target/artifacts/session-lock.elf", "docs/compiler.json")
    };
    let native = fs::read(root.join(elf))?;
    let declared: Value = serde_json::from_slice(&fs::read(root.join(meta))?)?;
    if research {
        ensure!(declared["elf_sha256"] == sha256_hex(&native));
    } else {
        ensure!(declared["elf_sha256"] == sha256_hex(&native)[2..]);
    }
    Ok(vec![rust, native])
}

fn deploy(net: &mut CkbDevnet, base: &str, code: &[Vec<u8>], owner: &Value, key: &Value) -> Result<Value> {
    let always = always_success_lock("0x");
    let mut outputs: Vec<_> = code.iter().map(|v| output((v.len() as u64 + 100) * SHANNONS, &always)).collect();
    let mut need = code.iter().map(|v| (v.len() as u64 + 100) * SHANNONS).sum::<u64>();
    for (_, programs) in MODES {
        let amount = (programs.len() as u64 + 1) * STAKE + SHANNONS;
        outputs.push(output(amount, owner));
        outputs.push(output(STAKE, key));
        need += amount + STAKE;
    }
    let funding = net.collect_spendable(need + 1000 * SHANNONS)?;
    outputs.push(output(funding["total_capacity"].as_u64().context("funds")? - need - SHANNONS, &always));
    let mut tx = build(funding_cells(&funding), outputs, vec![always_success_dep(base)])?;
    for (i, bytes) in code.iter().enumerate() {
        tx["outputs_data"][i] = json!(hex0x(bytes));
    }
    commit(net, &tx, "deployment")
}

fn identity(script: &Value) -> Result<Vec<u8>> {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone())?.into();
    Ok(script.calc_script_hash().as_slice().to_vec())
}
struct Trial<'a> {
    deploy: &'a Value,
    groups: &'a str,
    slot: usize,
    programs: &'a [usize],
    hashes: &'a [String],
}
impl Trial<'_> {
    fn owner(&self) -> &Value {
        &self.deploy["tx"]["outputs"][self.slot]["lock"]
    }
    fn key(&self) -> &Value {
        &self.deploy["tx"]["outputs"][self.slot + 1]["lock"]
    }
    fn script(&self, i: usize, deadline: bool) -> Result<Value> {
        let mut args = identity(self.owner())?;
        args.extend(identity(self.key())?);
        // In the mixed case the owner pre-authorizes the exact successor
        // native script when opening the Rust session. The native session
        // retains its independent cap and never accepts Rust change.
        let rollover = self.programs.len() == 2 && i == 0 && !deadline;
        args.extend((if rollover { STAKE } else { LIMIT }).to_le_bytes());
        args.extend(2_u64.to_le_bytes());
        let recipient = if rollover { identity(&self.script(1, false)?)? } else { identity(self.owner())? };
        args.extend(recipient);
        if deadline {
            args.extend(1_u64.to_le_bytes());
        }
        Ok(json!({"code_hash":self.hashes[i],"hash_type":"data2","args":hex0x(&args)}))
    }
    fn secp(&self) -> Value {
        json!({"dep_type":"dep_group","out_point":out_point(self.groups,0)})
    }
    fn deps(&self) -> Result<Vec<Value>> {
        let hash = committed_transaction_hash(self.deploy)?;
        Ok(self.programs.iter().map(|i| json!({"dep_type":"code","out_point":out_point(hash,*i as u64)})).collect())
    }
    fn create(&self) -> Result<Value> {
        let mut outputs = Vec::new();
        for &i in self.programs {
            outputs.push(output(STAKE, &self.script(i, false)?));
        }
        outputs.push(output(STAKE, &self.script(self.programs[0], true)?));
        build(&[input(self.deploy, self.slot as u64)], outputs, vec![self.secp()])
    }
    fn spend(&self, created: &Value) -> Result<Value> {
        let mut inputs = vec![input(self.deploy, (self.slot + 1) as u64)];
        let mut outputs = vec![output(STAKE, self.key())];
        let mut witnesses = vec!["0x".into()];
        for (n, &i) in self.programs.iter().enumerate() {
            inputs.push(input(created, n as u64));
            if n + 1 == self.programs.len() {
                outputs.push(output(STAKE - LIMIT, &self.script(i, false)?));
            }
            witnesses.push(if i == 0 { "0xcafe".into() } else { "0x".into() });
        }
        witnesses.push("0xf00d00ff".into());
        outputs.push(output(LIMIT + STAKE * (self.programs.len() as u64 - 1) - SHANNONS, self.owner()));
        let mut deps = self.deps()?;
        deps.insert(0, self.secp());
        let data = vec!["0x".into(); outputs.len()];
        let mut tx = transaction(&inputs, outputs, data, deps, witnesses, vec![])?;
        for i in 1..inputs.len() {
            tx["inputs"][i]["since"] = json!("0x8000000000000002");
        }
        Ok(tx)
    }
    fn reclaim(&self, spent: &Value) -> Result<Value> {
        let n = self.programs.len() as u64;
        let inputs = [input(spent, 2), input(spent, 1)];
        let mut deps = self.deps()?;
        deps.insert(0, self.secp());
        build(&inputs, vec![output(n * STAKE - 2 * SHANNONS, self.owner())], deps)
    }
    fn deadline(&self, created: &Value) -> Result<Value> {
        let mut tx =
            build(&[input(created, self.programs.len() as u64)], vec![output(STAKE - 100_000, self.owner())], self.deps()?)?;
        tx["inputs"][0]["since"] = json!("0x1");
        Ok(tx)
    }
    fn controls(&self, spend: &Value, deadline: &Value) -> Vec<(&'static str, Value, &str, &str, i8)> {
        let mut cases = vec![("missing key signature", spend.clone(), "Inputs[0].Lock", SECP, -2)];
        let paid = 2;
        for (n, &i) in self.programs.iter().enumerate() {
            let src = if n == 0 { "Inputs[1].Lock" } else { "Inputs[2].Lock" };
            if n + 1 == self.programs.len() {
                let mut large = spend.clone();
                large["outputs"][1]["capacity"] = json!(format!("0x{:x}", STAKE - LIMIT - 1));
                cases.push(("above limit", large, src, self.hashes[i].as_str(), if i == 0 { 12 } else { 5 }));
            }
            let mut early = spend.clone();
            early["inputs"][n + 1]["since"] = json!("0x8000000000000001");
            cases.push(("too young", early, src, self.hashes[i].as_str(), if i == 0 { 14 } else { 5 }));
        }
        let i = self.programs[0];
        let hash = self.hashes[i].as_str();
        let mut wrong = spend.clone();
        wrong["outputs"][paid]["lock"] = always_success_lock("0x");
        // A mutually incompatible second change is a protocol conflict.
        if self.programs.len() == 2 {
            let mut parallel = spend.clone();
            parallel["outputs"][paid]["capacity"] = json!(format!("0x{:x}", 2 * LIMIT - SHANNONS));
            parallel["outputs"].as_array_mut().unwrap().push(output(STAKE - LIMIT, &self.script(0, false).unwrap()));
            parallel["outputs_data"].as_array_mut().unwrap().push(json!("0x"));
            cases.push(("foreign Rust change", parallel, "Inputs[2].Lock", self.hashes[1].as_str(), 5));
        }
        if self.programs.len() == 1 {
            cases.push(("wrong recipient", wrong, "Inputs[1].Lock", hash, if i == 0 { 13 } else { 5 }));
        }
        let mut early = deadline.clone();
        early["inputs"][0]["since"] = json!("0x0");
        cases.push(("deadline not met", early, "Inputs[0].Lock", hash, if i == 0 { 21 } else { 5 }));
        let mut fee = deadline.clone();
        fee["outputs"][0]["capacity"] = json!(format!("0x{:x}", STAKE - 100_001));
        cases.push(("excess return fee", fee, "Inputs[0].Lock", hash, if i == 0 { 24 } else { 5 }));
        cases
    }
}

fn run(net: &mut CkbDevnet, genesis: &Value, code: &[Vec<u8>]) -> Result<Value> {
    let base = &genesis["transactions"][0];
    let cellbase = base["hash"].as_str().context("cellbase")?;
    let groups = genesis["transactions"][1]["hash"].as_str().context("dep group")?;
    ensure!(ckb_hash_hex(&decode_hex(base["outputs_data"][1].as_str().context("secp")?)?) == SECP);
    let (owner_sk, owner) = user()?;
    let (key_sk, key) = user()?;
    ensure!(owner != key);
    let mut deployment = deploy(net, cellbase, code, &owner, &key)?;
    let hashes: Vec<_> = code.iter().map(|v| ckb_hash_hex(v)).collect();
    let mut rows = json!({});
    for (offset, (name, programs)) in MODES.into_iter().enumerate() {
        let t = Trial { deploy: &deployment, groups, slot: 2 + 2 * offset, programs, hashes: &hashes };
        let mut init = t.create()?;
        sign(&mut init, 0, &owner_sk)?;
        let created = commit(net, &init, &format!("{name} open"))?;
        for _ in 0..2 {
            net.rpc("generate_block", vec![])?;
        }
        let mut pay = t.spend(&created)?;
        let deadline = t.deadline(&created)?;
        let mut denied = vec![];
        for (label, mut bad, source, hash, exit) in t.controls(&pay, &deadline) {
            if source != "Inputs[0].Lock" {
                sign(&mut bad, 0, &key_sk)?;
            }
            let mut rejection = net.dry_run_rejects(&bad, label, Some(source), Some(hash), Some(exit.into()))?;
            rejection["tx"] = bad;
            denied.push(rejection);
        }
        sign(&mut pay, 0, &key_sk)?;
        let spent = commit(net, &pay, &format!("{name} session payment"))?;
        let mut revoke = t.reclaim(&spent)?;
        sign(&mut revoke, 0, &owner_sk)?;
        let reclaimed = commit(net, &revoke, &format!("{name} owner revoke"))?;
        let returned = commit(net, &deadline, &format!("{name} deadline return"))?;
        rows[name] = json!({"creation":created,"spend":spent,"reclaimed":reclaimed,"deadline":returned,"rejections":denied});
    }
    for (i, elf) in code.iter().enumerate() {
        deployment["tx"]["outputs_data"][i] = json!({"sha256":sha256_hex(elf)});
    }
    Ok(json!({"deployment":deployment,"genesis_cellbase":cellbase,"genesis_dep_groups":groups,"trials":rows}))
}
fn main() -> Result<()> {
    let repo = Path::new(".deps/ckb").canonicalize()?;
    let binary = Path::new(&std::env::var("CKB_BIN")?).canonicalize()?;
    let version = String::from_utf8(Command::new(&binary).arg("--version").output()?.stdout)?;
    let pin = include_str!("../ckb.rev").trim();
    ensure!(version.starts_with(&format!("ckb 0.207.0 ({} ", &pin[..7])), "wrong version");
    let dir = fs::canonicalize(std::env::var("RUN_DIR")?)?;
    let research = match std::env::args().nth(1).as_deref() {
        None => false,
        Some("--admission") => true,
        _ => bail!("unknown deployment"),
    };
    let code = binaries(Path::new("."), research)?;
    let mut net = CkbDevnet::new(repo, binary.clone(), dir.clone())?;
    net.start()?;
    let genesis = net.get_block_by_number(0)?;
    let info = net.rpc("get_blockchain_info", vec![])?;
    ensure!(info["chain"] == "ckb_integration_test");
    let network = json!({"chain_id":info["chain"],"genesis_hash":genesis["header"]["hash"]});
    let run = run(&mut net, &genesis, &code)?;
    let report = json!({"ckb":version.trim(),"revision":pin,"binary_sha256":sha256_hex(&fs::read(binary)?),"network":network,"run":run});
    fs::write(dir.join("signed.json"), serde_json::to_string_pretty(&report)? + "\n")?;
    Ok(())
}

#[cfg(test)]
mod receipts;
