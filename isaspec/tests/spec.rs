use std::fs;

use assert_json_diff::assert_json_eq;
use isaspec::Module;

#[test]
fn round_trip() {
    let path = std::env::var("BIASM_AARCH64_SPEC_PATH").unwrap();
    let text = fs::read_to_string(&path).unwrap();
    let original: Module = serde_json::from_str(&text).unwrap();
    let serialized = serde_json::to_value(&original).unwrap();
    let reparsed: Module = serde_json::from_value(serialized.clone()).unwrap();
    let reserialized = serde_json::to_value(&reparsed).unwrap();
    assert_json_eq!(serialized, reserialized);
}
