use std::path::PathBuf;

use assert_json_diff::assert_json_eq;
use isaspec::store::Store;
use serde::Serialize;
use serde::de::DeserializeOwned;

#[test]
fn round_trip_aarch64() {
    round_trip("BIASM_AARCH64_SPEC_DIR");
}

#[test]
fn round_trip_bpf() {
    round_trip("BIASM_BPF_SPEC_DIR");
}

fn round_trip(spec_dir_var: &str) {
    let store = Store::new(PathBuf::from(std::env::var(spec_dir_var).unwrap()));
    assert_round_trip(&store.module().unwrap());
    if let Some(semantics) = store.semantics().unwrap() {
        assert_round_trip(&semantics);
    }
    if let Some(syntax) = store.syntax().unwrap() {
        assert_round_trip(&syntax);
    }
}

fn assert_round_trip<T: Serialize + DeserializeOwned>(original: &T) {
    let serialized = serde_json::to_value(original).unwrap();
    let reparsed: T = serde_json::from_value(serialized.clone()).unwrap();
    let reserialized = serde_json::to_value(&reparsed).unwrap();
    assert_json_eq!(serialized, reserialized);
}
