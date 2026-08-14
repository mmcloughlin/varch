//! Checks every encoding that specializes against its pseudocode.
//!
//! Every semantics the specializer builds runs against the pseudocode it
//! came from, on sampled field values, under the reference interpreter. No
//! instance may differ. Instances that stop at a path the profile does not
//! configure compare nothing, so they are counted separately.

use std::path::PathBuf;

use asl::differential::{Machine, Runner, Termination};
use semc::bind::{self, Binding};
use semc::differential::{Case, Cases, Sampler};
use semc::ir::Semantics;
use semc::specialize::{Outcome, Specializer};

mod common;

use common::{
    Architecture, asl_bundle_paths, asl_profile_path, aslref_path, on_a_deep_stack, test_seed,
};

/// Encodings that specialize, which is the comparable slice.
const EXPECTED_CASES: usize = 70;

/// Instances reaching a path the profile does not configure.
///
/// Three loads translate an address, and waiting for an interrupt routes
/// over exception levels the target does not have. Both sides stop at the
/// same point, so the instance says nothing about specialization. Pinning
/// the count means a rise in it fails rather than passing quietly.
const EXPECTED_UNSUPPORTED: usize = 97;

/// Instances sampled per encoding.
const INSTANCES_PER_ENCODING: usize = 32;

#[test]
fn test_agrees_with_pseudocode() {
    on_a_deep_stack(|| {
        // One seed decides the field values and the machine states alike.
        let seed = test_seed();
        let comparable = specialized_encodings();
        assert_eq!(comparable.len(), EXPECTED_CASES, "comparable encodings");

        // Sample each encoding's instances with its own sampler, so what an
        // encoding runs on does not depend on the encodings around it.
        let cases = Cases::new(
            comparable
                .iter()
                .map(|specialized| Case {
                    semantics: &specialized.semantics,
                    binding: &specialized.binding,
                    instances: Sampler::new(seed)
                        .sample(&specialized.semantics.params, INSTANCES_PER_ENCODING),
                })
                .collect(),
        );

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
        // An instance both sides stopped on compares nothing, so what the
        // run says rests on the ones that ran to completion.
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

/// One encoding's semantics, and the binding they were specialized from.
struct Specialized {
    semantics: Semantics,
    binding: Binding,
}

/// Specializes the whole architecture, keeping what built semantics.
fn specialized_encodings() -> Vec<Specialized> {
    let architecture = Architecture::open();
    let specializer =
        Specializer::new(&architecture.program).unwrap_or_else(|err| panic!("{err:#}"));

    let mut comparable = Vec::new();
    for binding in bind::bindings(&architecture.spec).expect("binding the architecture") {
        let outcome = specializer
            .specialize(&binding)
            .unwrap_or_else(|err| panic!("{err:#}"));
        if let Outcome::Semantics(semantics) = outcome {
            comparable.push(Specialized { semantics, binding });
        }
    }
    comparable
}
