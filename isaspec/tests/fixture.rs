//! Sanity test that the spec file parses into the typed representation and
//! serializes back to structurally identical JSON.

use std::path::PathBuf;

use isaspec::Module;
use serde_json::Value;

fn spec_path() -> PathBuf {
    match std::env::var_os("BIASM_ISASPEC_PATH") {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("spec.json"),
    }
}

#[test]
fn spec_json_parses_and_round_trips() {
    let text = std::fs::read_to_string(spec_path()).expect("read spec.json");
    let module: Module = serde_json::from_str(&text).expect("parse spec.json");
    let original: Value = serde_json::from_str(&text).expect("parse as Value");
    let reserialized = serde_json::to_value(&module).expect("serialize typed module");
    assert_eq!(original, reserialized);
}
