// SPDX-License-Identifier: MIT
//! Each paired fixture changes only the measured Script implementation.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
use cellscript_session_kit::sha;
use ckb_testtool::{
    builtin::ALWAYS_SUCCESS,
    ckb_script::ScriptGroupType,
    ckb_types::{
        bytes::Bytes,
        core::{ScriptHashType, TransactionBuilder, TransactionView},
        packed,
        prelude::*,
    },
    context::Context,
};
use serde_json::{Value, json};
use std::fs;
const MAX_CYCLES: u64 = 100_000_000;
const UNIT: u64 = 100_000_000;
fn cell(lock: &packed::Script, ty: Option<packed::Script>, capacity: u64) -> packed::CellOutput {
    packed::CellOutput::new_builder().lock(lock.clone()).type_(ty.pack()).capacity(capacity).build()
}

fn fixture_hash(ctx: &Context, tx: &TransactionView, selected: &packed::Script, point: &packed::OutPoint) -> String {
    let neutral = |c: packed::CellOutput| {
        let placeholder = packed::Script::new_builder().args(selected.args()).build();
        if c.lock() == *selected {
            c.as_builder().lock(placeholder).build()
        } else if c.type_().to_opt().as_ref() == Some(selected) {
            c.as_builder().type_(Some(placeholder).pack()).build()
        } else {
            c
        }
    };
    let deps =
        tx.cell_deps_iter()
            .map(|dep| {
                if dep.out_point() == *point { dep.as_builder().out_point(packed::OutPoint::default()).build() } else { dep }
            })
            .collect();
    let normalized =
        tx.as_advanced_builder().set_outputs(tx.outputs().into_iter().map(neutral).collect()).set_cell_deps(deps).build();
    let mut digests = vec![sha(normalized.data().as_slice())];
    for pt in tx.input_pts_iter() {
        let (input, data) = ctx.get_cell(&pt).unwrap();
        digests.push(sha(neutral(input).as_slice()));
        digests.push(sha(&data));
    }
    sha(digests.concat().as_bytes())
}

fn execute(case: &str, elf: &Bytes, expected: i8, reference: bool) -> (Value, Value) {
    let mut ctx = Context::new_with_deterministic_rng();
    let always = ctx.deploy_cell(ALWAYS_SUCCESS.clone());
    let mut benign = |tag| ctx.build_script_with_hash_type(&always, ScriptHashType::Data2, Bytes::from(vec![tag])).unwrap();
    let owner = benign(1);
    let key = benign(2);
    let recipient = benign(3);
    let stranger = benign(4);
    let asset = benign(5);
    let other = benign(6);
    let deadline = case.starts_with("return");
    let typed = case.contains("token");
    let group_size = if case.contains("16") {
        16
    } else if case.contains("overflow") || case.contains("second") {
        2
    } else {
        1
    };
    let mut args = owner.calc_script_hash().as_slice().to_vec();
    args.extend(key.calc_script_hash().as_slice());
    args.extend((100 * UNIT).to_le_bytes());
    args.extend(2u64.to_le_bytes());
    if typed {
        args.extend(asset.calc_script_hash().as_slice());
        args.extend(10_u128.to_le_bytes());
    }
    if !case.contains("open") {
        args.extend(recipient.calc_script_hash().as_slice());
    }
    if deadline {
        args.extend(42_u64.to_le_bytes());
    }
    if case == "short" {
        args.pop();
    }
    if case == "long" {
        args.push(0);
    }
    let point = ctx.deploy_cell(elf.clone());
    let selected = ctx.build_script_with_hash_type(&point, ScriptHashType::Data2, Bytes::copy_from_slice(&args)).unwrap();
    let mut b = TransactionBuilder::default();
    let mut add = |i, lock: &packed::Script, since: u64, capacity: u64, ty: Option<packed::Script>, bytes: Vec<u8>| {
        let p = packed::OutPoint::new([0x48; 32].pack(), i);
        ctx.create_cell_with_out_point(p.clone(), cell(lock, ty, capacity), bytes.into());
        packed::CellInput::new_builder().previous_output(p).since(since).build()
    };
    let principal = 600 * UNIT;
    if !deadline || case == "return-foreign" {
        let signer = match case {
            "owner" => &owner,
            "missing" | "return-foreign" => &stranger,
            _ => &key,
        };
        b = b.input(add(0_u32, signer, 0, principal, None, vec![]));
    }
    for i in 0..group_size {
        let mut data = vec![];
        let ty = if typed {
            let value = if case == "token-overflow" && i == 0 { u128::MAX } else { 50 };
            data = value.to_le_bytes().to_vec();
            if case == "token-short" {
                data.pop();
            }
            if case == "token-extension" {
                data.push(9);
            }
            Some(if case == "token-second-foreign" && i == 1 { other.clone() } else { asset.clone() })
        } else {
            None
        };
        let cap = if case == "capacity-overflow" && i == 0 { u64::MAX } else { principal };
        let since = if deadline {
            if case == "return-young" { 41 } else { 42 }
        } else if case == "second-young" && i == 1 {
            (1 << 63) | 1
        } else if case == "absolute" {
            2
        } else {
            (1 << 63) | 2
        };
        b = b.input(add(i + 1, &selected, since, cap, ty, data));
    }
    let total = principal * u64::from(group_size);
    let quantity = 50 * u128::from(group_size);
    let token = |n: u128| if typed { Bytes::from(n.to_le_bytes().to_vec()) } else { Bytes::new() };
    if deadline {
        let dest = if case == "return-wrong" { &stranger } else { &owner };
        let amount = if case == "return-token-less" { quantity - 1 } else { quantity };
        let paid = total - 100_000 - u64::from(case == "return-fee");
        b = b.output(cell(dest, typed.then(|| asset.clone()), paid)).output_data(token(amount).pack());
    } else {
        let change = total - 100 * UNIT - u64::from(case == "above-limit");
        let mut data = token(quantity - 10 - u128::from(case == "token-above")).to_vec();
        if case == "token-change-wide" {
            data.push(0);
        }
        let target = match case {
            "wrong-recipient" | "open" | "owner" => &stranger,
            "split" => &selected,
            "key-growth" => &key,
            _ => &recipient,
        };
        b = b
            .output(cell(&selected, typed.then(|| asset.clone()), change))
            .output_data(Bytes::from(data).pack())
            .output(cell(&key, None, principal))
            .output_data(Bytes::new().pack())
            .output(cell(target, typed.then(|| asset.clone()), total - change - 100_000))
            .output_data(token(10).pack());
    }
    for w in [vec![], vec![0xaa, 0xbb], vec![0xde; 4097]] {
        b = b.witness(Bytes::from(w).pack());
    }
    let tx = ctx.complete_tx(b.build());
    let whole = ctx.verify_tx(&tx, MAX_CYCLES);
    let kind = ScriptGroupType::Lock;
    let trace = cost_trace::measure(&ctx, &tx, &selected, kind, MAX_CYCLES);
    assert_eq!(trace.status, "measured", "{:?}", trace.unavailable_reason);
    let [vm] = trace.vms.as_slice() else { panic!("single group VM expected") };
    assert_eq!(vm.program_sha256, sha(elf));
    assert_eq!(vm.vm_version, 2);
    assert_eq!(trace.authoritative_cycles, trace.stepped_cycles);
    let exit = trace.exit_code.unwrap();
    assert_eq!(exit, expected, "{case}: reference {reference}");
    assert_eq!(whole.is_ok(), exit == 0, "{whole:?}");
    let fixture = json!({"fixture_sha256":fixture_hash(&ctx,&tx,&selected,&point),"tx_bytes":tx.data().as_slice().len(),
        "args_sha256":sha(&args),"args_bytes":args.len()});
    let instructions: u64 = vm.instructions.values().sum();
    let calls: u64 = vm.syscalls.values().sum();
    let surcharge: u64 = vm.pcs.values().map(|pc| pc.synchronous_syscall_cycles).sum();
    let group = json!({"exit":exit,"group_cycles":trace.authoritative_cycles.unwrap(),"transaction_cycles":whole.ok(),
        "instructions":instructions,"syscall_count":calls,"syscalls":vm.syscalls,"synchronous_syscall_cycles":surcharge,
        "stack_bytes":vm.observed_stack_bytes,"touched_bytes":vm.touched_guest_page_bytes,
        "script_hash":hex::encode(selected.calc_script_hash().as_slice())});
    (fixture, group)
}

fn facts(elf: &Bytes) -> Value {
    json!({"vm_version":2,"hash_type":"data2","elf_bytes":elf.len(),"elf_sha256":sha(elf),
        "code_hash":hex::encode(packed::CellOutput::calc_data_hash(elf).as_slice()),
        "code_cell_shannons":(elf.len() as u64+61)*UNIT})
}

#[test]
fn paired_execution() {
    let rust: Bytes = fs::read("target/rust-lock").unwrap().into();
    let native: Bytes = fs::read("target/artifacts/session-lock.elf").unwrap().into();
    let mut rows = vec![];
    for (name, code) in [
        ("owner", 0),
        ("open", 0),
        ("capped", 0),
        ("short", 10),
        ("long", 10),
        ("missing", 11),
        ("second-young", 14),
        ("absolute", 14),
        ("above-limit", 12),
        ("capacity-overflow", 15),
        ("wrong-recipient", 13),
        ("split", 16),
        ("key-growth", 17),
        ("token-open", 0),
        ("token", 0),
        ("token-extension", 0),
        ("token-change-wide", 19),
        ("token-short", 19),
        ("token-above", 20),
        ("token-overflow", 15),
        ("token-second-foreign", 18),
        ("return", 0),
        ("return-open", 0),
        ("return-young", 21),
        ("return-fee", 24),
        ("return-wrong", 23),
        ("return-foreign", 22),
        ("return-token-open", 0),
        ("return-token-less", 23),
        ("return-token-16", 0),
        ("return-16", 0),
    ] {
        let (fixture, a) = execute(name, &rust, code, true);
        let (same, b) = execute(name, &native, code, false);
        assert_eq!(fixture, same, "{name}");
        rows.push(json!({"case":name,"fixture":fixture,"rust":a,"cellscript":b}));
    }
    let report = json!({"rust":facts(&rust),"cellscript":facts(&native),"rows":rows});
    let snapshot = serde_json::to_string_pretty(&report).unwrap() + "\n";
    fs::write("target/results.json", &snapshot).unwrap();
    assert_eq!(sha(snapshot.as_bytes()), sha(&fs::read("docs/results.json").unwrap()));
}
