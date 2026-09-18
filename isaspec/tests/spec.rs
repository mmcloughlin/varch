use std::path::PathBuf;

use assert_json_diff::assert_json_eq;
use isaspec::Module;
use isaspec::store::Store;

#[test]
fn round_trip() {
    let dir = PathBuf::from(std::env::var("BIASM_AARCH64_SPEC_DIR").unwrap());
    let original = Store::new(dir).module().unwrap();
    let serialized = serde_json::to_value(&original).unwrap();
    let reparsed: Module = serde_json::from_value(serialized.clone()).unwrap();
    let reserialized = serde_json::to_value(&reparsed).unwrap();
    assert_json_eq!(serialized, reserialized);
}
