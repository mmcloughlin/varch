use assert_json_diff::assert_json_eq;
use isaspec::Module;

const FIXTURE: &str = include_str!("../spec.json");

#[test]
fn round_trip() {
    let original: Module = serde_json::from_str(FIXTURE).expect("parse");
    let serialized = serde_json::to_value(&original).expect("serialize");
    let reparsed: Module = serde_json::from_value(serialized.clone()).expect("reparse");
    let reserialized = serde_json::to_value(&reparsed).expect("reserialize");
    assert_json_eq!(serialized, reserialized);
}
