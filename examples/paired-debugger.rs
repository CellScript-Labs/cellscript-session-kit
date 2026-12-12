// SPDX-License-Identifier: MIT
//! Transparent recorder for the upstream VM runner. Only the original debugger
//! supplies output to Vitest. The second execution has its own acceptance gate.
use cellscript_artifact_checker::ckb_blake2b256;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    process::{self, Command, Output, Stdio},
};

fn run(args: &[String], fixture: &[u8]) -> Output {
    let mut child = Command::new(env::var_os("SESSION_DEBUGGER").unwrap())
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(fixture).unwrap();
    child.wait_with_output().unwrap()
}
fn field<T: std::str::FromStr>(text: &str, label: &str) -> Option<T> {
    text.split_once(label)?.1.split_whitespace().next()?.split('(').next()?.parse().ok()
}
fn metrics(output: &Output) -> Value {
    let msg = format!("{}\n{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let code = field::<i8>(&msg, "Run result:");
    let cycles = field::<u64>(&msg, "All cycles:");
    assert_eq!(output.status.success(), code == Some(0), "{msg}");
    json!({"code":code,"cycles":cycles,"status":output.status.code()})
}
fn bytes(data: &[u8]) -> String {
    format!("0x{}", hex::encode(data))
}
fn replace(lock: &mut Value, selected: &Value, new: &str) -> usize {
    if lock != selected {
        return 0;
    }
    lock["code_hash"] = json!(new);
    1
}
fn compare(root: &Path, args: &[String], fixture: &[u8], reference: &Output) {
    let arg = |name| args.windows(2).find(|a| a[0] == name).map(|a| a[1].as_str()).unwrap();
    let mut tx: Value = serde_json::from_slice(fixture).unwrap();
    let index: usize = arg("--cell-index").parse().unwrap();
    let selected = tx["mock_info"]["inputs"][index]["output"]["lock"].clone();
    let original = fs::read(root.join("rust-lock")).unwrap();
    let old = bytes(&ckb_blake2b256(&original));
    if arg("--script-group-type") != "lock" || arg("--cell-type") != "input" || selected["code_hash"] != old {
        return;
    }
    let kind = selected["hash_type"].clone();
    let size = (selected["args"].as_str().unwrap().len() - 2) / 2;
    let native = fs::read(root.join("artifacts/session-lock.elf")).unwrap();
    let new = bytes(&ckb_blake2b256(&native));
    let mut ins = 0;
    let mut outs = 0;
    // A recipient can be a different session Lock. Retain every other
    // complete script identity and the original code dependency.
    for cell in tx["mock_info"]["inputs"].as_array_mut().unwrap() {
        ins += replace(&mut cell["output"]["lock"], &selected, &new);
    }
    for cell in tx["tx"]["outputs"].as_array_mut().unwrap() {
        outs += replace(&mut cell["lock"], &selected, &new);
    }
    let code = bytes(&original);
    let mut dep = tx["mock_info"]["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["data"] == code && cell["cell_dep"]["dep_type"] == "code")
        .unwrap()
        .clone();
    dep["data"] = json!(bytes(&native));
    dep["cell_dep"]["out_point"]["tx_hash"] = json!(new);
    let point = &dep["cell_dep"]["out_point"];
    assert!(ins > 0);
    assert!(tx["mock_info"]["cell_deps"].as_array().unwrap().iter().all(|cell| &cell["cell_dep"]["out_point"] != point));
    assert!(tx["tx"]["inputs"].as_array().unwrap().iter().all(|input| &input["previous_output"] != point));
    tx["tx"]["cell_deps"].as_array_mut().unwrap().push(dep["cell_dep"].clone());
    tx["mock_info"]["cell_deps"].as_array_mut().unwrap().push(dep);
    let changed = serde_json::to_vec(&tx).unwrap();
    let result = run(args, &changed);
    let left = metrics(reference);
    let right = metrics(&result);
    let id = hex::encode(Sha256::digest(fixture));
    let record = json!({"fixture":id,"index":index,"args_bytes":size,"hash_type":kind,
        "replaced":[ins,outs],"rust":left,"native":right});
    let dir = root.join("paired");
    if left["code"].is_null()
        || right["code"].is_null()
        || left["cycles"].is_null()
        || right["cycles"].is_null()
        || (left["code"] == 0) != (right["code"] == 0)
    {
        fs::write(dir.join(format!("{id}-{index}.tx")), fixture).unwrap();
        fs::write(dir.join(format!("{id}-{index}.log")), format!("{reference:?}\n{result:?}")).unwrap();
    }
    let mut log = fs::OpenOptions::new().append(true).create(true).open(dir.join("observations.ndjson")).unwrap();
    let line = format!("{record}\n");
    assert_eq!(log.write(line.as_bytes()).unwrap(), line.len());
}
fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let mut fixture = Vec::new();
    io::stdin().read_to_end(&mut fixture).unwrap();
    let reference = run(&args, &fixture);
    if args.windows(2).any(|a| a == ["--tx-file", "-"]) {
        let root = env::var_os("SESSION_OUTPUT").unwrap();
        compare(Path::new(&root), &args, &fixture, &reference);
    }
    io::stdout().write_all(&reference.stdout).unwrap();
    io::stderr().write_all(&reference.stderr).unwrap();
    process::exit(reference.status.code().unwrap());
}
