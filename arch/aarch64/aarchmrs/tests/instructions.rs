use std::path::PathBuf;

use aarchmrs::instructions::InstructionInstructions;
use assert_json_diff::assert_json_eq;

fn aarchmrs_root() -> PathBuf {
    PathBuf::from(std::env::var("VARCH_AARCHMRS_DATA_PATH").expect("VARCH_AARCHMRS_DATA_PATH"))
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
    let original = load_instructions();
    let serialized = serde_json::to_value(&original).expect("serialize");
    let reparsed: InstructionInstructions =
        serde_json::from_value(serialized.clone()).expect("reparse");
    let reserialized = serde_json::to_value(&reparsed).expect("reserialize");
    assert_json_eq!(serialized, reserialized);
}
