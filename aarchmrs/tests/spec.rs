use std::path::PathBuf;

use aarchmrs::spec::{Ancestor, Spec};

fn instructions_json() -> PathBuf {
    PathBuf::from(std::env::var("BIASM_AARCHMRS_DATA_PATH").expect("BIASM_AARCHMRS_DATA_PATH"))
        .join("Instructions.json")
}

#[test]
fn finds_add_64_addsub_shift() {
    let spec = Spec::from_path(instructions_json()).expect("load spec");
    let encoding = spec
        .find_encoding("ADD_64_addsub_shift")
        .expect("encoding present");
    assert_eq!(encoding.name(), "ADD_64_addsub_shift");
    let ancestor_names: Vec<&str> = encoding
        .ancestors
        .iter()
        .map(|a| match a {
            Ancestor::Set(s) => s.name.0.as_str(),
            Ancestor::Group(g) => g.name.0.as_str(),
        })
        .collect();
    assert_eq!(ancestor_names, ["A64", "dpreg", "addsub_shift"]);
    for encodeset in encoding.encodesets() {
        assert_eq!(encodeset.width, 32);
    }
}
