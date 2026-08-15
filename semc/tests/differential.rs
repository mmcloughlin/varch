//! Checks every encoding that specializes against its pseudocode.
//!
//! Every semantics the specializer builds runs against the pseudocode it
//! came from, on sampled field values, under the reference interpreter. No
//! instance may differ.

use std::path::PathBuf;

use asl::differential::{Machine, Runner, Termination};
use semc::architecture::Specialization;
use semc::differential::{Case, Cases, Sampler};
use semc::specialize::Specializer;

mod common;

use common::{
    Architecture, asl_bundle_paths, asl_profile_path, aslref_path, on_a_deep_stack, test_seed,
};

/// Number of encodings that specialize.
const EXPECTED_CASES: usize = 70;

/// Number of instances reaching a path the profile does not configure.
///
/// Loads translate an address, and waiting for an interrupt routes over
/// exception levels the target does not have. Both sides stop at the same
/// point, so the instance says nothing about specialization.
const EXPECTED_UNSUPPORTED: usize = 97;

/// Number of instances sampled per encoding.
const INSTANCES_PER_ENCODING: usize = 32;

#[test]
fn test_agrees_with_pseudocode() {
    on_a_deep_stack(|| {
        // One seed decides the field values and the machine states alike.
        let seed = test_seed();
        let architecture = Architecture::open();
        let specializer =
            Specializer::new(&architecture.program).unwrap_or_else(|err| panic!("{err:#}"));
        let specialization = Specialization::build(&architecture.spec, &specializer)
            .unwrap_or_else(|err| panic!("{err:#}"));

        let mut comparable = Vec::new();
        for entry in specialization.entries() {
            let Some(semantics) = entry.semantics() else {
                continue;
            };
            comparable.push(Case {
                semantics,
                binding: &entry.binding,
                instances: Sampler::new(seed, &semantics.encoding)
                    .sample(&semantics.params, INSTANCES_PER_ENCODING),
            });
        }
        assert_eq!(comparable.len(), EXPECTED_CASES, "comparable encodings");
        let cases = Cases::new(comparable);

        let machine = Machine {
            sources: asl_bundle_paths(),
            patches: vec![asl_profile_path()],
        };
        let runner = Runner::new(
            aslref_path(),
            machine,
            PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("differential"),
            seed,
        );
        let suite = cases.suite().unwrap_or_else(|err| panic!("{err:#}"));
        let report = runner.run(&suite).unwrap_or_else(|err| panic!("{err:#}"));

        // Nothing may stop the interpreter, since a path it cannot run
        // through is one the patch makes throw.
        for crash in &report.crashes {
            eprintln!("{} stopped the interpreter:\n{}", crash.label, crash.stderr);
        }
        assert!(
            report.crashes.is_empty(),
            "instances stopped the interpreter"
        );

        // Every instance must have agreed.
        let disagreed: Vec<String> = report
            .verdicts
            .iter()
            .filter(|verdict| !verdict.agreed())
            .map(|verdict| cases.describe_verdict(verdict))
            .collect();
        assert!(
            disagreed.is_empty(),
            "semantics disagree with the pseudocode:\n{}",
            disagreed.join("\n")
        );

        // Count the instances that compared nothing.
        let unsupported = report
            .verdicts
            .iter()
            .filter(|verdict| verdict.a == Termination::Unsupported)
            .count();
        let compared = report.verdicts.len() - unsupported;
        println!("instances: {compared} compared, {unsupported} unsupported");
        assert_eq!(unsupported, EXPECTED_UNSUPPORTED, "unsupported instances");
        assert!(compared > 0, "nothing was compared");
    });
}
