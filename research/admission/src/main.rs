// SPDX-License-Identifier: MIT
//! Rebuild signed Session Kit transactions with Recipe and both ProtocolBundle checkers.
//! Based on the MIT iCKB admission study, see NOTICE.md.
use cellscript::{
    package::frozen_interface::{EntrySelection, compile_module, compile_ordinary_module},
    protocol_bundle::{
        check_compiled_protocol_bundle_file, check_protocol_bundle_file,
        recipe::{Recipe, RecipeRole},
    },
};
use cellscript_ckb_adapter::{materialize_compiled_protocol_bundle_report, materialize_protocol_bundle_report};
use ckb_types::{packed, prelude::*};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, process::Command};

fn hash(bytes: &[u8]) -> String {
    format!("0x{}", hex::encode(cellscript::ckb_blake2b256(bytes)))
}
fn decode(x: &Value) -> Vec<u8> {
    hex::decode(x.as_str().unwrap().strip_prefix("0x").unwrap()).unwrap()
}
fn number(x: &Value) -> u64 {
    u64::from_str_radix(x.as_str().unwrap().strip_prefix("0x").unwrap(), 16).unwrap()
}
fn point(x: &Value) -> Value {
    json!({"index":number(&x["index"]),"tx_hash":x["tx_hash"]})
}
fn write(path: &Path, data: &Value) {
    fs::write(path, serde_json::to_string_pretty(data).unwrap() + "\n").unwrap()
}

// Bind the package and genesis from the archived lock, independently of transaction data.
fn stage(path: &Path) {
    fs::create_dir_all(path.join("src")).unwrap();
    fs::copy("src/session.cell", path.join("src/main.cell")).unwrap();
    for file in ["Cell.toml", "Cell.lock"] {
        fs::copy(Path::new("research/admission/package").join(file), path.join(file)).unwrap();
    }
}

fn cell(tx: &Value, i: usize) -> Value {
    let out = &tx["outputs"][i];
    let data = &tx["outputs_data"][i];
    let packed: packed::CellOutput = serde_json::from_value::<ckb_jsonrpc_types::CellOutput>(out.clone()).unwrap().into();
    let commitment = hash(&[packed.as_slice(), &decode(data)].concat());
    json!({"cell_commitment":commitment,"capacity":number(&out["capacity"]),"lock":out["lock"],"type":out["type"],"data":data})
}
fn bytes(v: &[u8]) -> String {
    format!("0x{}", hex::encode(v))
}
fn sha(v: &[u8]) -> String {
    bytes(&Sha256::digest(v))
}
fn unpack(tx: &Value) -> packed::Transaction {
    serde_json::from_value::<ckb_jsonrpc_types::Transaction>(tx.clone()).unwrap().into()
}
fn script_hash(script: &Value) -> String {
    let script: packed::Script = serde_json::from_value::<ckb_jsonrpc_types::Script>(script.clone()).unwrap().into();
    bytes(script.calc_script_hash().as_slice())
}

fn main() {
    let build_only = std::env::args().nth(1).as_deref() == Some("--build");
    let work = Path::new("target/admission-review");
    let pkg = work.join("session");
    stage(&pkg);
    let path = pkg.canonicalize().unwrap();
    let root = camino::Utf8Path::from_path(&path).unwrap();
    let name = "session-lock";
    let entry = "session";
    let select = EntrySelection::Lock(entry.into());
    let module = compile_ordinary_module(root, "dev", Default::default(), select.clone()).unwrap();
    let independent = compile_module(root, "dev", Default::default(), select).unwrap();
    let [elf, metadata, record, map] = independent.bundle();
    assert_eq!(module.artifact(), elf);
    let (chain, genesis) = module.deployment_network();
    let network = json!({"chain_id":chain,"genesis_hash":genesis});
    let meta = module.metadata();
    let strict = cellscript::proof_plan::soundness::check_metadata(meta, true);
    assert_eq!(strict.issue_count, 0, "{:?}", strict.issues);
    let public = fs::read(format!("target/artifacts/{name}.elf")).unwrap();
    assert_eq!(public.as_slice(), elf);
    eprintln!("{entry} public={} candidate={} identical={}", public.len(), elf.len(), elf == public);
    let profile = &meta.target_profile;
    assert_eq!(profile.minimum_vm_version, 2);
    assert_eq!(profile.deployment_hash_types, ["data2"]);
    let effects = &meta.locks.iter().find(|a| a.name == entry).unwrap().effects;
    let compiled = json!({"public_sha256":sha(&public),"elf_sha256":sha(elf),"elf_bytes":elf.len(),"same_elf":elf==public,
            "proof_records":meta.runtime.proof_plan.len(),"strict_issues":strict.issue_count,"effects":effects});
    fs::write(work.join(format!("{name}.elf")), elf).unwrap();
    write(&work.join("compiled.json"), &compiled);
    if build_only {
        return;
    }
    fs::write(work.join(format!("{name}.json")), metadata).unwrap();
    fs::write(work.join(format!("{name}.record")), record).unwrap();
    fs::write(work.join(format!("{name}.map")), map).unwrap();
    write(&work.join(format!("{name}.ordinary.json")), &serde_json::to_value(meta).unwrap());
    let mut pair = vec![];
    for (mode, file) in [("developer", format!("{name}.ordinary.json")), ("architect", format!("{name}.json"))] {
        let sdk = format!("{name}-{mode}-sdk");
        let status = Command::new(std::env::var("SDK_CLI").unwrap())
            .current_dir(work)
            .args(["gen-builder", "--metadata", &file, "--target", "typescript", "--output", &sdk])
            .status()
            .unwrap();
        assert!(status.success());
        let mut d = json!({"id":entry,"package_coordinate":module.package_coordinate(),"lock_node_id":module.lock_node_identity(),
                "entry":{"kind":"lock","name":entry},"script_role":"lock",
                "files":{"artifact":format!("{name}.elf"),"metadata":file,"builder_manifest":format!("{sdk}/cellscript-builder-manifest.json")},
                "deployment":{"network":network,"artifact_hash":hex::encode(cellscript::ckb_blake2b256(elf)),"script":null,
                "code_cell_dep":{"out_point":{"tx_hash":null,"index":1},"dep_type":"code"}}});
        if mode == "developer" {
            d["compiled_source"] = json!({"package":"session","environment":"dev"});
        } else {
            d["files"]["lowering_record"] = json!(format!("{name}.record"));
            d["files"]["source_map"] = json!(format!("{name}.map"));
        }
        pair.push(d);
    }
    review(work, network, pair);
}

fn review(work: &Path, network: Value, items: Vec<Value>) {
    let raw = fs::read("docs/signed.json").unwrap();
    let archive: Value = serde_json::from_slice(&raw).unwrap();
    assert_eq!(network, archive["network"]);
    let saved = &archive["run"];
    let deploy = &saved["deployment"];
    let mut restored = deploy["tx"].clone();
    for (index, bin) in
        [fs::read("target/rust-lock").unwrap(), fs::read(work.join("session-lock.elf")).unwrap()].into_iter().enumerate()
    {
        assert_eq!(restored["outputs_data"][index], json!({"sha256":sha(&bin)}));
        restored["outputs_data"][index] = json!(bytes(&bin));
    }
    assert_eq!(deploy["tx_hash"], bytes(unpack(&restored).calc_tx_hash().as_slice()));
    assert_eq!(deploy["status"]["status"], "committed");
    let mut steps = vec![];
    for mode in ["rust", "cellscript", "mixed"] {
        let trial = &saved["trials"][mode];
        for kind in ["creation", "spend", "reclaimed", "deadline"] {
            let tx = &trial[kind];
            eprintln!("Checking {mode} {kind}");
            steps.push(check(work, &network, &items, tx, deploy, trial, kind, mode));
        }
    }
    let compiled: Value = serde_json::from_slice(&fs::read(work.join("compiled.json")).unwrap()).unwrap();
    let result = json!({"compiler":include_str!("../compiler.rev").trim(),"sdk":include_str!("../sdk.rev").trim(),
        "public_compiler":fs::read_to_string("compiler.rev").unwrap().trim(),
        "source_sha256":sha(&fs::read("src/session.cell").unwrap()),"signed_sha256":sha(&raw),
        "deployment":deploy["tx_hash"],"artifacts":compiled,"network":network,"steps":steps});
    write(&work.join("evidence.json"), &result);
}

#[allow(clippy::too_many_arguments)]
fn check(
    work: &Path,
    network: &Value,
    items: &[Value],
    receipt: &Value,
    deploy: &Value,
    trial: &Value,
    kind: &str,
    mode: &str,
) -> Value {
    assert_eq!(receipt["status"]["status"], "committed");
    let tx = &receipt["tx"];
    let original = unpack(tx);
    assert_eq!(receipt["tx_hash"], bytes(original.calc_tx_hash().as_slice()));
    let mut inputs = vec![];
    for input in tx["inputs"].as_array().unwrap() {
        let prev = &input["previous_output"];
        let source =
            [deploy, &trial["creation"], &trial["spend"]].into_iter().find(|s| s["tx_hash"] == prev["tx_hash"]).unwrap();
        let n = number(&prev["index"]) as usize;
        let mut resolved = cell(&source["tx"], n);
        let prev = point(&input["previous_output"]);
        assert_eq!(prev, json!({"tx_hash":source["tx_hash"],"index":n}));
        resolved["out_point"] = prev;
        resolved["since"] = json!(number(&input["since"]));
        inputs.push(resolved);
    }
    let outputs: Vec<_> = (0..original.raw().outputs().len()).map(|i| cell(tx, i)).collect();
    let ports = |prefix: &str, len: usize| (0..len).map(|i| format!("{prefix}{i}")).collect::<Vec<_>>();
    let ins = ports("in", inputs.len());
    let outs = ports("out", outputs.len());
    let mut recipe = json!({"roots":["transfer"],"actions":{"transfer":{"inputs":ins,"outputs":outs,"children":[]}}});
    let mut descriptors = [vec![], vec![]];
    let mut roles = vec![];
    let mut expected = vec![];
    let mut dep_claims = vec![];
    let deps: Vec<_> = tx["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|d| json!({"out_point":point(&d["out_point"]),"dep_type":d["dep_type"]}))
        .collect();
    let native_hash = format!("0x{}", items[0]["deployment"]["artifact_hash"].as_str().unwrap());
    let id = "session-input";
    let location = "input";
    let role = "lock";
    for (index, cell) in inputs.iter().enumerate() {
        let script = &cell[role];
        if script["code_hash"] != native_hash {
            continue;
        }
        assert!(expected.is_empty());
        let port = &ins[index];
        expected.push((script_hash(script), role, index, location));
        assert_eq!(script["hash_type"], "data2");
        for (side, set) in descriptors.iter_mut().enumerate() {
            let mut item = items[side].clone();
            item["id"] = json!(id);
            item["deployment"]["script"] = script.clone();
            item["deployment"]["code_cell_dep"]["out_point"]["tx_hash"] = deploy["tx_hash"].clone();
            assert!(deps.contains(&item["deployment"]["code_cell_dep"]));
            set.push(item);
        }
        recipe["actions"]["transfer"]["children"].as_array_mut().unwrap().push(json!(id));
        recipe["actions"][id] = json!({"entry":{"entry":items[0]["entry"],"slot_action":"transfer","location":location,
            "port":port,"script_role":role,"script":script}});
        roles.push(json!({"artifact":id,"name":port,"location":location,"index":index,"ownership":"shared-read",
            "expected_lock":cell["lock"],"expected_type":cell["type"],"cell_commitment":cell["cell_commitment"],"exact_capacity":cell["capacity"]}));
        for (di, d) in deps.iter().enumerate() {
            dep_claims.push(json!({"artifact":id,"name":format!("dependency-{di}"),"index":di,"cell_dep":d}));
        }
    }
    let active = mode != "rust" && kind != "creation" && !(kind == "deadline" && mode == "mixed");
    assert_eq!(active, !expected.is_empty());
    let parse = |recipe: Value| serde_json::from_value::<Recipe>(recipe).unwrap().plan().unwrap();
    let plan = parse(recipe.clone());
    let bind = |ports: &[String], cells: Vec<Value>| {
        ports.iter().zip(cells).map(|(port, cell)| (RecipeRole::new("transfer", port), cell)).collect()
    };
    let inputs = plan.bind_inputs(bind(&ins, inputs)).unwrap();
    let outputs = plan.bind_outputs(bind(&outs, outputs)).unwrap();
    let mut slots = vec![];
    let mut owners = vec![];
    let mut lengths = vec![];
    for (index, slot) in original.witnesses().into_iter().enumerate() {
        let raw = slot.raw_data();
        lengths.push(raw.len());
        if index == 0 && kind != "deadline" {
            let parsed = packed::WitnessArgs::from_slice(&raw).unwrap();
            assert!(parsed.input_type().is_none() && parsed.output_type().is_none());
            let lock = parsed.lock().to_opt().unwrap().raw_data();
            assert_eq!(lock.len(), 65);
            slots.push(json!({"lock":hash(&lock),"lock_bytes":bytes(&lock)}));
        } else {
            let (label, domain) = if index >= ins.len() {
                ("signed-extra", "secp256k1-blake160-sighash-all")
            } else if raw.is_empty() {
                ("empty", "unsigned-session-placeholder")
            } else {
                ("opaque", "untouched-legacy-session")
            };
            let abi = hash(label.as_bytes());
            let digest = hash(&raw);
            slots.push(json!({"raw":{"bytes":bytes(&raw),"schema_hash":abi,"commitment":digest}}));
            if active {
                // Explicit builder ownership for this transaction only. Session Lock
                // does not read these bytes. Only the extra slot is signed by secp.
                owners.push(json!({"name":format!("slot-{index}"),"artifact":id,"field":"raw","index":index,
                    "ownership":"exclusive-write","abi":abi,"value_commitment":digest,"signing_domain":domain}));
            }
        }
    }
    let fee = if kind == "deadline" { 100_000 } else { 100_000_000 };
    let mut input = json!({"schema":"cellscript-protocol-bundle-input-v1","network":network,
        "transaction":{"version":number(&tx["version"]),"inputs":inputs,"outputs":outputs,"cell_deps":deps,
            "header_deps":tx["header_deps"],"witnesses":slots,"fee_policy_hash":hash(format!("exact-{fee}").as_bytes()),
            "change_policy_hash":hash(b"exact-outputs")},
        "roles":roles,"header_deps":[],"cell_deps":dep_claims,"witnesses":owners});
    let mut result = json!({"trial":mode,"operation":kind,"node_status":receipt["status"]["status"],
        "tx_hash":receipt["tx_hash"],"signed_sha256":sha(original.as_slice()),"bytes":original.as_slice().len(),
        "recipe":recipe,"witness_bytes":lengths,"native_groups":expected.len()});
    let mut reports = vec![];
    for (assurance, set) in ["developer", "architect"].into_iter().zip(descriptors) {
        input["artifacts"] = json!(set);
        let path = work.join(format!("{mode}-{kind}-{assurance}.json"));
        write(&path, &input);
        let validate = |p: &Path| {
            if assurance == "developer" { check_compiled_protocol_bundle_file(p) } else { check_protocol_bundle_file(p) }
        };
        let verdict = validate(&path);
        if !active {
            let err = verdict.unwrap_err();
            assert!(err.message.contains("ProtocolBundle must contain between 1 and"), "{err:?}");
            result[assurance] = json!({"admitted":false,"reason":err.message});
            continue;
        }
        let report = verdict.unwrap();
        assert_eq!(report.status, "ok", "{:?}", report.conflicts);
        for item in &set {
            let name = item["id"].as_str().unwrap();
            assert_eq!(report.evidence.metadata_transaction_validation[name].status, "ok");
        }
        let probe = work.join("changed.json");
        for (j, slot) in slots.iter().enumerate().filter(|(_, s)| s.get("raw").is_some()) {
            let mut changed = input.clone();
            changed["transaction"]["witnesses"][j]["raw"]["bytes"] =
                json!(format!("{}01", slot["raw"]["bytes"].as_str().unwrap()));
            write(&probe, &changed);
            assert!(validate(&probe).unwrap_err().message.contains("does not match"));
        }
        if kind != "deadline" {
            let mut changed = input.clone();
            let mut signature = decode(&slots[0]["lock_bytes"]);
            signature[0] ^= 1;
            changed["transaction"]["witnesses"][0]["lock_bytes"] = json!(bytes(&signature));
            write(&probe, &changed);
            let error = validate(&probe).unwrap_err();
            assert!(error.message.contains("witness[0].lock_bytes does not match"), "{error:?}");
            let mut changed = input.clone();
            changed["transaction"]["cell_deps"].as_array_mut().unwrap().swap(0, 1);
            write(&probe, &changed);
            assert!(validate(&probe).unwrap().conflicts.iter().any(|c| c.code == "PB203"));
        }
        reports.push(report);
    }
    if !active {
        return result;
    }
    let [developer, architect] = reports.as_slice() else { unreachable!() };
    plan.check_compiled_projection(&developer.bundle).unwrap();
    plan.check_bundle(&architect.bundle).unwrap();
    if kind != "deadline" {
        let mut wrong = recipe.clone();
        wrong["actions"][id]["entry"]["port"] = json!("in0");
        let misplaced = parse(wrong);
        assert!(misplaced.check_compiled_projection(&developer.bundle).is_err());
        assert!(misplaced.check_bundle(&architect.bundle).is_err());
    }
    let dev = serde_json::to_vec(&developer).unwrap();
    let arch = serde_json::to_vec(&architect).unwrap();
    assert_ne!(developer.bundle_hash, architect.bundle_hash);
    assert!(materialize_protocol_bundle_report(&dev).is_err());
    assert!(materialize_compiled_protocol_bundle_report(&dev, &architect.bundle_hash).is_err());
    let (a, da) = materialize_compiled_protocol_bundle_report(&dev, &developer.bundle_hash).unwrap();
    let (b, db) = materialize_protocol_bundle_report(&arch).unwrap();
    assert_eq!(da.script_groups, db.script_groups);
    assert_eq!(da.script_groups.len(), expected.len());
    assert_eq!(da.artifact_assurance, "compiled-source");
    assert_eq!(db.artifact_assurance, "independent");
    for (assurance, tx, ev) in [("developer", a, da), ("architect", b, db)] {
        assert_eq!(tx.data().as_slice(), original.as_slice());
        assert_eq!(ev.raw_transaction_hash, receipt["tx_hash"]);
        assert_eq!(ev.network_chain_id, network["chain_id"]);
        assert_eq!(ev.network_genesis_hash, network["genesis_hash"]);
        assert_eq!(ev.fee_shannons, fee);
        for (script, role, index, location) in &expected {
            let group = ev.script_groups.iter().find(|g| g.script_hash == *script && g.script_role == *role).unwrap();
            let checked = if *location == "input" { &group.input_indexes } else { &group.output_indexes };
            assert_eq!(checked.iter().map(|c| c.global_index as usize).collect::<Vec<_>>(), [*index]);
        }
        result[assurance] = json!({"admitted":true,"assurance":ev.artifact_assurance,"groups":ev.script_groups,"fee_shannons":ev.fee_shannons});
    }
    result["controls"] = json!({"wrong_recipe_port":kind!="deadline","raw_byte_controls":owners.len(),"assurance_mixing":true,
        "stale_signature_commitment_and_dep_order_checked":kind!="deadline"});
    result
}
