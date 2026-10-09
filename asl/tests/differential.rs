//! A self-test of the differential harness.
//!
//! Every comparison here is trivial ASL with a known answer, so what is
//! under test is the harness rather than what it is comparing.

use std::path::PathBuf;

use asl::differential::{Comparison, Runner, Suite, Termination};

mod common;

use common::{aslref_path, target_machine};

/// Functions the comparisons call.
const DECLARATIONS: &str = "
func writes_zeros()
begin
    X{64}(5) = Zeros{64}();
end;

func writes_ones()
begin
    X{64}(5) = Ones{64}();
end;

func writes_x0()
begin
    X{64}(5) = X{64}(0);
end;

func crashes()
begin
    assert FALSE;
end;

func does_nothing()
begin
    pass;
end;

func sets_branch_taken()
begin
    BranchTaken = TRUE;
end;

func clears_branch_taken()
begin
    BranchTaken = FALSE;
end;

func unsupported()
begin
    if AArch64_InterruptPending() then
        X{64}(5) = Ones{64}();
    end;
end;
";

fn comparison(label: &str, a: &str, b: &str) -> Comparison {
    Comparison {
        label: label.to_string(),
        group: label.to_string(),
        a: a.to_string(),
        b: b.to_string(),
    }
}

fn runner(work_dir: &str) -> Runner {
    Runner::new(
        aslref_path(),
        target_machine(),
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(work_dir),
        1,
    )
}

fn suite(comparisons: Vec<Comparison>) -> Suite {
    Suite::new(DECLARATIONS.to_string(), comparisons).expect("a well formed suite")
}

/// Every way two calls can end.
#[test]
fn test_compares_two_calls() {
    let suite = suite(vec![
        comparison("same", "writes_zeros()", "writes_zeros()"),
        comparison("different", "writes_zeros()", "writes_ones()"),
        comparison("both_except", "Undefined()", "Undefined()"),
        comparison("one_excepts", "Undefined()", "does_nothing()"),
        comparison("both_unsupported", "unsupported()", "unsupported()"),
        comparison("one_unsupported", "unsupported()", "does_nothing()"),
        comparison("reads_state", "writes_x0()", "writes_zeros()"),
        comparison(
            "branch_taken",
            "sets_branch_taken()",
            "clears_branch_taken()",
        ),
    ]);
    let report = runner("compares")
        .run(&suite)
        .expect("running the comparisons");
    // Every comparison answered, and none crashed.
    assert!(report.crashes.is_empty(), "{:?}", report.crashes);
    assert_eq!(report.verdicts.len(), suite.comparisons().len());

    // Identical calls agree.
    let same = &report.verdicts[0];
    assert!(same.agreed(), "{same:?}");
    assert_eq!(same.a, Termination::Completed);

    // Differing calls name the slot and what each side left in it.
    let different = &report.verdicts[1];
    assert!(!different.agreed());
    assert_eq!(different.differences.len(), 1, "{different:?}");
    let difference = &different.differences[0];
    assert_eq!(difference.slot, "X5");
    assert_eq!(difference.a.to_string(), "0x0000000000000000");
    assert_eq!(difference.b.to_string(), "0xffffffffffffffff");

    // Both taking an exception is agreement.
    let both_except = &report.verdicts[2];
    assert!(both_except.agreed(), "{both_except:?}");
    assert_eq!(both_except.a, Termination::Exception);

    // One taking an exception is not, and leaves no state to differ in.
    let one_excepts = &report.verdicts[3];
    assert!(!one_excepts.agreed(), "{one_excepts:?}");
    assert_eq!(one_excepts.a, Termination::Exception);
    assert_eq!(one_excepts.b, Termination::Completed);
    assert!(one_excepts.differences.is_empty(), "{one_excepts:?}");

    // A path the profile does not configure is an outcome, not a crash.
    let both_unsupported = &report.verdicts[4];
    assert!(both_unsupported.agreed(), "{both_unsupported:?}");
    assert_eq!(both_unsupported.a, Termination::Unsupported);

    // One side reaching it and the other not is a disagreement.
    let one_unsupported = &report.verdicts[5];
    assert!(!one_unsupported.agreed(), "{one_unsupported:?}");
    assert_eq!(one_unsupported.a, Termination::Unsupported);
    assert_eq!(one_unsupported.b, Termination::Completed);

    // The state a comparison starts from reaches the registers, and comes
    // back in the order it went in.
    let reads_state = &report.verdicts[6];
    assert!(!reads_state.agreed(), "{reads_state:?}");
    assert_eq!(reads_state.differences.len(), 1, "{reads_state:?}");
    let seeded = &reads_state.differences[0];
    assert_eq!(seeded.slot, "X5");
    assert_eq!(seeded.a.to_string(), "0x956472b44e5ff59c");
    assert_eq!(seeded.b.to_string(), "0x0000000000000000");

    // Check comparison of boolean slots, specifically the BranchTaken flag.
    let branch_taken = &report.verdicts[7];
    assert!(!branch_taken.agreed(), "{branch_taken:?}");
    assert_eq!(branch_taken.differences.len(), 1, "{branch_taken:?}");
    let difference = &branch_taken.differences[0];
    assert_eq!(difference.slot, "BranchTaken");
    assert_eq!(difference.a.to_string(), "0x01");
    assert_eq!(difference.b.to_string(), "0x00");
}

/// A comparison that stops the interpreter is a crash, and the ones after
/// it still run.
#[test]
fn test_resumes_after_crash() {
    let suite = suite(vec![
        comparison("before", "writes_zeros()", "writes_zeros()"),
        comparison("fatal", "crashes()", "writes_zeros()"),
        comparison("after", "writes_zeros()", "writes_ones()"),
    ]);
    let report = runner("resumes")
        .run(&suite)
        .expect("running the comparisons");

    // The comparison that crashed is named, with what the interpreter said.
    assert_eq!(report.crashes.len(), 1, "{:?}", report.crashes);
    let crash = &report.crashes[0];
    assert_eq!(crash.label, "fatal");
    assert!(crash.stderr.contains("Dynamic error"), "{}", crash.stderr);

    // The ones either side of it still answered.
    let labels: Vec<&str> = report
        .verdicts
        .iter()
        .map(|verdict| verdict.label.as_str())
        .collect();
    assert_eq!(labels, ["before", "after"]);
    assert!(report.verdicts[0].agreed());
    assert!(!report.verdicts[1].agreed());
}

/// A program that does not type check never runs, which is not a crash.
#[test]
fn test_reports_unstarted_program() {
    let suite = Suite::new(
        format!("{DECLARATIONS}\nfunc broken()\nbegin\n    nosuchfunc();\nend;\n"),
        vec![comparison("unreached", "does_nothing()", "does_nothing()")],
    )
    .expect("a well formed suite");
    let error = runner("never_ran")
        .run(&suite)
        .expect_err("a program that does not type check");
    let message = format!("{error:#}");
    assert!(message.contains("did not start"), "{message}");
    assert!(message.contains("Undefined identifier"), "{message}");
}
