use isaspec::Module;

const FIXTURE: &str = include_str!("../spec.json");

#[test]
fn round_trip() {
    let m1: Module = serde_json::from_str(FIXTURE).unwrap();
    let text = serde_json::to_string_pretty(&m1).unwrap();
    let m2: Module = serde_json::from_str(&text).unwrap();
    assert_eq!(m1, m2);
}
