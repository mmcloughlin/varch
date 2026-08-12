//! Specializing the whole architecture, and checking the semantics it builds.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use asl::program::Program;
use mra::spec::Spec;
use mra::xml;
use semc::bind;
use semc::ir::Semantics;
use semc::specialize::{Outcome, Specializer};
use semc::validate;

mod common;

use common::{asl_bundle_paths, asl_export_path, aslref_path, isa_data_path, on_a_deep_stack};

/// Where the expected semantics live, one file per encoding.
const EXPECTED_SEMANTICS_PATH: &str = "tests/expected";

/// What the architecture specializes to, by outcome.
const EXPECTED_OUTCOME_COUNTS: &[(&str, usize)] = &[
    ("dynamic-slice", 9),
    ("dynamic-width", 2),
    ("semantics", 70),
    ("surviving-branch", 4251),
];

#[test]
fn test_specializes_architecture() {
    on_a_deep_stack(|| {
        let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
        let spec =
            Spec::from_xml(&xml::Spec::new(isa_data_path())).expect("reading the architecture");
        let specializer = Specializer::new(&program).unwrap_or_else(|err| panic!("{err:#}"));

        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut printed = String::new();
        let mut semantics: HashMap<String, String> = HashMap::new();
        for binding in &bind::bindings(&spec).expect("binding the architecture") {
            let outcome = specializer
                .specialize(binding)
                .unwrap_or_else(|err| panic!("{err:#}"));
            match outcome {
                Outcome::Semantics(built) => {
                    *counts.entry("semantics").or_default() += 1;
                    check_validity(&built);
                    let text = built.to_string();
                    printed.push_str(&text);
                    printed.push('\n');
                    semantics.insert(binding.encoding.clone(), text);
                }
                Outcome::Unsupported(unsupported) => {
                    *counts.entry(unsupported.construct.label()).or_default() += 1;
                }
            }
        }

        assert_eq!(counts, EXPECTED_OUTCOME_COUNTS.iter().copied().collect());
        check_expected(&semantics);
        type_check(&printed);
    });
}

/// Golden test of named encodings against their expected semantics.
fn check_expected(semantics: &HashMap<String, String>) {
    let mut checked = 0;
    for entry in
        fs::read_dir(Path::new(EXPECTED_SEMANTICS_PATH)).expect("reading the expected semantics")
    {
        let path = entry.expect("an expected file").path();
        let name = path.file_stem().expect("a file name").to_string_lossy();
        let expected = fs::read_to_string(&path).expect("reading an expected file");
        let built = semantics
            .get(name.as_ref())
            .unwrap_or_else(|| panic!("no semantics for {name}"));
        assert_eq!(built.trim_end(), expected.trim_end(), "{name}");
        checked += 1;
    }
    assert!(
        checked > 0,
        "no expected semantics found under {EXPECTED_SEMANTICS_PATH}"
    );
}

/// Check semantics against the properties their type cannot state.
///
/// A violation says what is wrong without saying where, so the semantics are
/// printed beside it.
fn check_validity(semantics: &Semantics) {
    let violations = validate::validate(semantics);
    let mut reported = Vec::new();
    for violation in &violations {
        reported.push(violation.to_string());
    }
    assert!(
        violations.is_empty(),
        "{} is not valid:\n{}\n\n{semantics}",
        semantics.encoding,
        reported.join("\n")
    );
}

/// Type check the semantics with the bundle they are written against.
///
/// This is what checks that the names, widths and calls specialization derived
/// agree with the architecture.
fn type_check(source: &str) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("semantics.asl");
    fs::write(&path, source).expect("writing the semantics");
    let output = Command::new(aslref_path())
        .args(["--no-exec", "--version-eac1"])
        .args(asl_bundle_paths())
        .arg(&path)
        .output()
        .expect("running aslref");
    assert!(
        output.status.success(),
        "aslref rejected the semantics in {}:\n{}",
        path.display(),
        String::from_utf8_lossy(&output.stderr)
    );
}
