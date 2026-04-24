use isaspec::Module;

const FIXTURE: &str = include_str!("../spec.json");

#[test]
fn round_trip() {
    let original: Module = serde_json::from_str(FIXTURE).unwrap();
    let serialized = serde_json::to_string_pretty(&original).unwrap();
    let reparsed: Module = serde_json::from_str(&serialized).unwrap();
    assert_eq!(original, reparsed);
}
