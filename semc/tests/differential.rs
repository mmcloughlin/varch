//! The differential over every encoding that specializes.
//!
//! Every semantics the specializer builds runs against the pseudocode it
//! came from, on sampled field values, under the reference interpreter. No
//! instance may differ. Instances that stop at a path the profile does not
//! configure compare nothing, so they are counted separately.

use std::path::PathBuf;

use asl::differential::{Machine, Runner, Termination};
use asl::program::Program;
use mra::spec::Spec;
use mra::xml;
use semc::bind::{self, Binding};
use semc::differential::{self, Case, Sampler};
use semc::ir::Semantics;
use semc::specialize::{Outcome, Specializer};

mod common;

use common::{
    asl_bundle_paths, asl_export_path, asl_profile_path, aslref_path, differential_seed,
    isa_data_path, on_a_deep_stack,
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
const INSTANCES: usize = 32;

#[test]
fn test_semantics_agree_with_pseudocode() {
    on_a_deep_stack(|| {
        // Report the seed, which decides the field values and the machine
        // states alike.
        let seed = differential_seed();
        println!("seed: {seed} (replay with BIASM_DIFFERENTIAL_SEED={seed})");

        let comparable = specialize_architecture();
        assert_eq!(comparable.len(), EXPECTED_CASES, "comparable encodings");

        // Sample each encoding's instances with its own sampler, so what an
        // encoding runs on does not depend on the encodings around it.
        let cases: Vec<Case> = comparable
            .iter()
            .map(|(semantics, binding)| Case {
                semantics,
                binding,
                instances: Sampler::new(seed).sample(&semantics.params, INSTANCES),
            })
            .collect();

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
        let suite = differential::suite(&cases).unwrap_or_else(|err| panic!("{err:#}"));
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
            .map(|verdict| describe(verdict, &cases))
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

/// A disagreement, with the values that reproduce it.
fn describe(verdict: &asl::differential::Verdict, cases: &[Case]) -> String {
    let mut lines = vec![format!(
        "{}: reference {:?}, semantics {:?}",
        verdict.label, verdict.a, verdict.b
    )];
    for difference in &verdict.differences {
        lines.push(format!(
            "  {}: reference {}, semantics {}",
            difference.slot, difference.a, difference.b
        ));
    }
    if let Some(instance) = instance_of(verdict, cases) {
        let fields: Vec<String> = instance
            .fields
            .iter()
            .map(|field| format!("{}={}", field.name, field.value))
            .collect();
        lines.push(format!("  on {}", fields.join(", ")));
    }
    lines.join("\n")
}

/// The instance a verdict's label names.
fn instance_of<'a>(
    verdict: &asl::differential::Verdict,
    cases: &'a [Case],
) -> Option<&'a differential::Instance> {
    let (encoding, index) = verdict.label.rsplit_once('/')?;
    let case = cases
        .iter()
        .find(|case| case.semantics.encoding == encoding)?;
    case.instances.get(index.parse::<usize>().ok()?)
}

/// Specialize the whole architecture, keeping what built semantics.
fn specialize_architecture() -> Vec<(Semantics, Binding)> {
    let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
    let spec = Spec::from_xml(&xml::Spec::new(isa_data_path())).expect("reading the architecture");
    let specializer = Specializer::new(&program).unwrap_or_else(|err| panic!("{err:#}"));

    let mut comparable = Vec::new();
    for binding in bind::bindings(&spec).expect("binding the architecture") {
        let outcome = specializer
            .specialize(&binding)
            .unwrap_or_else(|err| panic!("{err:#}"));
        if let Outcome::Semantics(semantics) = outcome {
            comparable.push((semantics, binding));
        }
    }
    comparable
}
