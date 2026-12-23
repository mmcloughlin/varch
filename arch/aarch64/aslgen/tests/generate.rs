//! Generating the per-instruction ASL from the real MRA corpus.

use std::collections::HashMap;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use aslgen::func::Func;
use mra::{spec, xml};

/// Where the expected functions live, one file per function.
const EXPECTED: &str = "tests/expected";

fn funcs() -> Vec<Func> {
    let root = PathBuf::from(std::env::var("BIASM_ISA_DATA_PATH").unwrap());
    let xml_spec = xml::Spec::new(root);
    let spec = spec::Spec::from_xml(&xml_spec).unwrap();
    aslgen::generator::funcs(&spec)
}

#[test]
fn test_function_count() {
    assert_eq!(funcs().len(), 3312);
}

/// Check named functions against their expected text.
#[test]
fn test_expected_functions() {
    let rendered: HashMap<String, String> = funcs()
        .iter()
        .map(|func| (func.name().to_string(), func.to_string()))
        .collect();

    let mut checked = 0;
    for entry in fs::read_dir(Path::new(EXPECTED)).unwrap() {
        let path = entry.unwrap().path();
        if path.extension() != Some(OsStr::new("asl")) {
            continue;
        }
        let name = path.file_stem().unwrap().to_str().unwrap();
        let expected = fs::read_to_string(&path).unwrap();
        let got = rendered
            .get(name)
            .unwrap_or_else(|| panic!("no function named {name}"));
        assert_eq!(got.as_str(), expected.trim_end(), "{name}");
        checked += 1;
    }
    assert!(checked > 0, "no expected functions found under {EXPECTED}");
}
