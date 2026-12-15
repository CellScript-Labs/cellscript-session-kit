// SPDX-License-Identifier: MIT
//! Trace the original VM runner inputs, including repeated invocations, separately from timing.
#[allow(dead_code)]
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_measurement.rs"]
mod cost_measurement;
#[rustfmt::skip]
#[path = "../.deps/cellscript/tests/support/cost_trace.rs"]
mod cost_trace;
#[path = "support/substitute.rs"]
mod substitute;

use cellscript_session_kit::sha;
use ckb_mock_tx_types::{MockTransaction, ReprMockTransaction};
use ckb_testtool::{ckb_script::ScriptGroupType, ckb_types::prelude::*, context::Context};
use serde_json::{Value, json};
use std::{collections::BTreeMap, fs};

fn profile(row: &Value, original: &[u8], program: Option<&[u8]>) -> Value {
    let index = row["index"].as_u64().unwrap() as usize;
    let id = row["fixture"].as_str().unwrap();
    let fixture = fs::read(format!("target/corpus/{id}.json")).unwrap();
    assert_eq!(sha(&fixture), id);
    let mut tx: Value = serde_json::from_slice(&fixture).unwrap();
    let side = if let Some(native) = program {
        let selected = tx["mock_info"]["inputs"][index]["output"]["lock"].clone();
        assert_eq!(row["replaced"], json!(substitute::substitute(&mut tx, &selected, original, native)));
        "native"
    } else {
        "rust"
    };
    let mock: MockTransaction = serde_json::from_value::<ReprMockTransaction>(tx).unwrap().into();
    let script = mock.mock_info.inputs[index].output.lock();
    assert!(mock.mock_info.header_deps.is_empty() && mock.mock_info.extensions.is_empty());
    let mut ctx = Context::new_with_deterministic_rng();
    for cell in mock.mock_info.inputs {
        ctx.create_cell_with_out_point(cell.input.previous_output(), cell.output, cell.data);
    }
    for dep in mock.mock_info.cell_deps {
        ctx.create_cell_with_out_point(dep.cell_dep.out_point(), dep.output, dep.data);
    }
    let tx_bytes = mock.tx.as_slice().len();
    let witness_vector_bytes = mock.tx.witnesses().as_slice().len();
    let witness_payload_bytes = mock.tx.witnesses().into_iter().map(|v| v.raw_data().len()).sum::<usize>();
    let trace = cost_trace::measure(&ctx, &mock.tx.into_view(), &script, ScriptGroupType::Lock, 100_000_000);
    assert_eq!(trace.status, "measured", "{id} {:?}", trace.unavailable_reason);
    assert_eq!(trace.stepped_cycles, trace.authoritative_cycles);
    assert_eq!(row[side]["code"], trace.exit_code.unwrap(), "{id}");
    assert_eq!(row[side]["cycles"], trace.authoritative_cycles.unwrap(), "{id}");
    let [vm] = trace.vms.as_slice() else { panic!("expected one VM") };
    assert_eq!(vm.program_sha256, sha(program.unwrap_or(original)));
    json!({
        "exit": trace.exit_code.unwrap(),
        "cycles": trace.authoritative_cycles.unwrap(),
        "tx_bytes": tx_bytes,
        "witness_vector_bytes": witness_vector_bytes,
        "witness_payload_bytes": witness_payload_bytes,
        "instructions": vm.instructions.values().sum::<u64>(),
        "stack_bytes": vm.observed_stack_bytes,
        "touched_bytes": vm.touched_guest_page_bytes,
        "syscalls": vm.syscalls,
        "syscall_count": vm.syscalls.values().sum::<u64>(),
        "synchronous_syscall_cycles": vm.pcs.values().map(|p| p.synchronous_syscall_cycles).sum::<u64>()
    })
}

fn main() {
    let rust = fs::read("target/rust-lock").unwrap();
    let native = fs::read("target/artifacts/session-lock.elf").unwrap();
    let log = fs::read_to_string("target/paired/observations.ndjson").unwrap();
    let mut unique = BTreeMap::new();
    let mut faults = 0;
    for line in log.lines() {
        let row: Value = serde_json::from_str(line).unwrap();
        if row["hash_type"] == "data" {
            assert!(row["rust"]["code"].is_null() && row["native"]["code"].is_null());
            faults += 1;
            continue;
        }
        assert_eq!(row["rust"]["code"], row["native"]["code"]);
        let key = (row["fixture"].as_str().unwrap().to_string(), row["index"].as_u64().unwrap());
        let (prior, repeats) = unique.entry(key).or_insert_with(|| (row.clone(), 0usize));
        assert_eq!(*prior, row);
        *repeats += 1;
    }
    assert_eq!(faults, 1);
    let rows = unique.into_values().collect::<Vec<_>>();
    assert_eq!(rows.len(), 11650);
    assert_eq!(rows.iter().map(|r| r.1).sum::<usize>(), 12893);
    let workers = std::thread::available_parallelism().unwrap().get().min(12);
    let output = std::thread::scope(|scope| {
        let mut threads = Vec::new();
        for chunk in rows.chunks(rows.len().div_ceil(workers)) {
            let (rust, native) = (&rust, &native);
            threads.push(scope.spawn(move || {
                let mut out = String::new();
                for (row, count) in chunk {
                    let record = json!({
                        "fixture": row["fixture"],
                        "index": row["index"],
                        "count": count,
                        "args_bytes": row["args_bytes"],
                        "rust": profile(row, rust, None),
                        "native": profile(row, rust, Some(native))
                    });
                    out.push_str(&record.to_string());
                    out.push('\n');
                }
                out
            }));
        }
        threads.into_iter().map(|h| h.join().unwrap()).collect::<String>()
    });
    fs::write("target/paired/profile.ndjson", output).unwrap();
}
