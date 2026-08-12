//! Specializing the whole architecture, and type checking what it produces.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use asl::program::Program;
use mra::spec::Spec;
use mra::xml;
use semc::bind;
use semc::specialize::{Outcome, Specializer};

mod common;

use common::{asl_bundle_paths, asl_export_path, aslref_path, isa_data_path, on_a_deep_stack};

/// What the architecture specializes to, by outcome.
const EXPECTED_OUTCOME_COUNTS: &[(&str, usize)] = &[
    ("dynamic-slice", 9),
    ("dynamic-width", 2),
    ("semantics", 70),
    ("surviving-branch", 4251),
];

#[test]
fn test_specializes_the_architecture() {
    on_a_deep_stack(|| {
        let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
        let spec =
            Spec::from_xml(&xml::Spec::new(isa_data_path())).expect("reading the architecture");
        let specializer = Specializer::new(&program).unwrap_or_else(|err| panic!("{err:#}"));

        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
        let mut printed = String::new();
        for binding in &bind::bindings(&spec).expect("binding the architecture") {
            let outcome = specializer
                .specialize(binding)
                .unwrap_or_else(|err| panic!("specializing {}: {err:#}", binding.encoding));
            match outcome {
                Outcome::Semantics(semantics) => {
                    *counts.entry("semantics").or_default() += 1;
                    printed.push_str(&semantics.to_string());
                    printed.push('\n');
                }
                Outcome::Unsupported(unsupported) => {
                    *counts.entry(unsupported.construct.label()).or_default() += 1;
                }
            }
        }

        assert_eq!(counts, EXPECTED_OUTCOME_COUNTS.iter().copied().collect());
        type_check(&printed);
    });
}

/// Type check the semantics with the bundle they are written against.
///
/// This validates that names, widths and calls derived by the specializer are
/// valid and consistent with the architecture.
fn type_check(source: &str) {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("semantics.asl");
    std::fs::write(&path, source).expect("writing the semantics");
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
