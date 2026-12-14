// SPDX-License-Identifier: MIT
use cellscript_artifact_checker::ckb_blake2b256;
use serde_json::{Value, json};

pub fn bytes(data: &[u8]) -> String {
    format!("0x{}", hex::encode(data))
}
fn replace(lock: &mut Value, selected: &Value, new: &str) -> usize {
    if lock != selected {
        return 0;
    }
    lock["code_hash"] = json!(new);
    1
}

pub fn substitute(tx: &mut Value, selected: &Value, original: &[u8], native: &[u8]) -> [usize; 2] {
    let new = bytes(&ckb_blake2b256(native));
    let mut ins = 0;
    let mut outs = 0;
    // A recipient can be a different session Lock. Retain every other
    // complete script identity and the original code dependency.
    for cell in tx["mock_info"]["inputs"].as_array_mut().unwrap() {
        ins += replace(&mut cell["output"]["lock"], selected, &new);
    }
    for cell in tx["tx"]["outputs"].as_array_mut().unwrap() {
        outs += replace(&mut cell["lock"], selected, &new);
    }
    let code = bytes(original);
    let mut dep = tx["mock_info"]["cell_deps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|cell| cell["data"] == code && cell["cell_dep"]["dep_type"] == "code")
        .unwrap()
        .clone();
    dep["data"] = json!(bytes(native));
    dep["cell_dep"]["out_point"]["tx_hash"] = json!(new);
    let point = &dep["cell_dep"]["out_point"];
    assert!(ins > 0);
    assert!(tx["mock_info"]["cell_deps"].as_array().unwrap().iter().all(|cell| &cell["cell_dep"]["out_point"] != point));
    assert!(tx["tx"]["inputs"].as_array().unwrap().iter().all(|input| &input["previous_output"] != point));
    tx["tx"]["cell_deps"].as_array_mut().unwrap().push(dep["cell_dep"].clone());
    tx["mock_info"]["cell_deps"].as_array_mut().unwrap().push(dep);

    [ins, outs]
}
