// SPDX-License-Identifier: MIT
use camino::Utf8Path;
use cellscript_session_kit::compile;
use std::fs;

fn main() {
    let report =
        compile("session-lock", "session", "src/session.cell", Utf8Path::new("target/artifacts"), Default::default());
    let text = serde_json::to_string_pretty(&report).unwrap() + "\n";
    fs::write("target/compiler.json", &text).unwrap();
    print!("{text}");
}
