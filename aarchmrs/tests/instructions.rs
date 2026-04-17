use std::path::PathBuf;

use aarchmrs::instructions::InstructionInstructions;
use assert_json_diff::assert_json_eq;

fn aarchmrs_root() -> PathBuf {
    PathBuf::from(std::env::var("BIASM_AARCHMRS_DATA_PATH").expect("BIASM_AARCHMRS_DATA_PATH"))
}

fn load_instructions() -> InstructionInstructions {
    let path = aarchmrs_root().join("Instructions.json");
    let text = std::fs::read_to_string(&path).expect("read Instructions.json");
    serde_json::from_str(&text).expect("deserialize")
}

/// Deserialization covers every field in the JSON via `deny_unknown_fields`.
#[test]
fn deserialize_instructions() {
    load_instructions();
}

/// Serialize then deserialize is the identity at the typed level.
#[test]
fn typed_round_trip() {
    let t1 = load_instructions();
    let json1 = serde_json::to_value(&t1).expect("serialize t1");
    let t2: InstructionInstructions = serde_json::from_value(json1.clone()).expect("reparse");
    let json2 = serde_json::to_value(&t2).expect("serialize t2");
    assert_json_eq!(json1, json2);
}
