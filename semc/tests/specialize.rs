//! Specializing the whole architecture, and checking the semantics it builds.

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use semc::architecture::{Bucket, Specialization};
use semc::ir::Semantics;
use semc::specialize::Specializer;
use semc::support::Construct;
use semc::validate;

mod common;

use common::{Architecture, asl_bundle_paths, aslref_path, on_a_deep_stack};

/// Where the expected semantics live, one file per encoding.
const EXPECTED_SEMANTICS_PATH: &str = "tests/expected";

/// What the architecture specializes to, by outcome.
const EXPECTED_OUTCOME_COUNTS: &[(Bucket, usize)] = &[
    (Bucket::Semantics, 289),
    (Bucket::Undefined, 4010),
    (Bucket::Declined(Construct::SurvivingBranch), 1),
    (Bucket::Declined(Construct::MixedReturn), 8),
    (Bucket::Declined(Construct::DynamicWidth), 2),
    (Bucket::Declined(Construct::DynamicSlice), 10),
    (Bucket::Declined(Construct::RecordValue), 1),
    (Bucket::Declined(Construct::UnhandledExpression), 8),
    (Bucket::Declined(Construct::UnhandledStatement), 3),
];

#[test]
fn test_specializes_architecture() {
    on_a_deep_stack(|| {
        let architecture = Architecture::open();
        let specializer =
            Specializer::new(&architecture.program).unwrap_or_else(|err| panic!("{err:#}"));

        let specialization = Specialization::build(&architecture.spec, &specializer)
            .unwrap_or_else(|err| panic!("{err:#}"));

        let expected: BTreeMap<Bucket, usize> = EXPECTED_OUTCOME_COUNTS.iter().copied().collect();
        assert_eq!(specialization.coverage().buckets(), &expected);

        let mut printed = String::new();
        let mut semantics: HashMap<String, String> = HashMap::new();
        for entry in specialization.entries() {
            let Some(built) = entry.semantics() else {
                continue;
            };
            check_validity(built);
            let text = built.to_string();
            printed.push_str(&text);
            printed.push('\n');
            semantics.insert(entry.binding.encoding.clone(), text);
        }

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

/// Validates that semantics are well formed.
fn check_validity(semantics: &Semantics) {
    let violations = validate::validate(semantics);
    let mut reported = Vec::new();
    for violation in &violations {
        reported.push(violation.to_string());
    }
    // A violation says what is wrong and not where, so the semantics go with it.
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
