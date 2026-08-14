//! Tests the differential harness against `aslref`, on hand-written
//! comparisons.

use std::path::PathBuf;

use asl::differential::{Comparison, Machine, Runner, Suite, Termination};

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

func dies()
begin
    assert FALSE;
end;

func does_nothing()
begin
    pass;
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
        state_index: 0,
        a: a.to_string(),
        b: b.to_string(),
    }
}

fn runner(work_dir: &str) -> Runner {
    let machine = Machine {
        sources: bundle_paths(),
        patches: vec![file_from_env("BIASM_ASL_PROFILE_PATH")],
    };
    Runner::new(
        file_from_env("BIASM_ASLREF_PATH"),
        machine,
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(work_dir),
        1,
    )
}

/// A suite over the shared declarations.
fn suite(comparisons: Vec<Comparison>) -> Suite {
    Suite {
        declarations: DECLARATIONS.to_string(),
        comparisons,
    }
}

/// Every way two calls can end, since the corpus differential expects them
/// all to agree.
#[test]
fn test_compares_two_calls() {
    let suite = suite(vec![
        comparison("same", "writes_zeros()", "writes_zeros()"),
        comparison("different", "writes_zeros()", "writes_ones()"),
        comparison("both_except", "Undefined()", "Undefined()"),
        comparison("one_excepts", "Undefined()", "does_nothing()"),
        comparison("both_unsupported", "unsupported()", "unsupported()"),
        comparison("one_unsupported", "unsupported()", "does_nothing()"),
    ]);
    let report = runner("compares")
        .run(&suite)
        .expect("running the comparisons");
    assert!(report.crashes.is_empty(), "{:?}", report.crashes);
    assert_eq!(report.verdicts.len(), suite.comparisons.len());

    let same = &report.verdicts[0];
    assert!(same.agreed(), "{same:?}");
    assert_eq!(same.a, Termination::Completed);

    let different = &report.verdicts[1];
    assert!(!different.agreed());
    assert_eq!(different.differences.len(), 1, "{different:?}");
    let difference = &different.differences[0];
    assert_eq!(difference.slot, "X5");
    assert_eq!(difference.a.to_string(), "0x0000000000000000");
    assert_eq!(difference.b.to_string(), "0xffffffffffffffff");

    let both_except = &report.verdicts[2];
    assert!(both_except.agreed(), "{both_except:?}");
    assert_eq!(both_except.a, Termination::Exception);

    let one_excepts = &report.verdicts[3];
    assert!(!one_excepts.agreed(), "{one_excepts:?}");
    assert_eq!(one_excepts.a, Termination::Exception);
    assert_eq!(one_excepts.b, Termination::Completed);
    assert!(one_excepts.differences.is_empty(), "{one_excepts:?}");

    // A path the profile does not configure is an outcome, not a crash.
    let both_unsupported = &report.verdicts[4];
    assert!(both_unsupported.agreed(), "{both_unsupported:?}");
    assert_eq!(both_unsupported.a, Termination::Unsupported);

    let one_unsupported = &report.verdicts[5];
    assert!(!one_unsupported.agreed(), "{one_unsupported:?}");
    assert_eq!(one_unsupported.a, Termination::Unsupported);
    assert_eq!(one_unsupported.b, Termination::Completed);
}

/// A comparison the interpreter dies on is a crash, and the ones after it
/// still run.
#[test]
fn test_resumes_after_crash() {
    let suite = suite(vec![
        comparison("before", "writes_zeros()", "writes_zeros()"),
        comparison("fatal", "dies()", "writes_zeros()"),
        comparison("after", "writes_zeros()", "writes_ones()"),
    ]);
    let report = runner("resumes")
        .run(&suite)
        .expect("running the comparisons");

    assert_eq!(report.crashes.len(), 1, "{:?}", report.crashes);
    let crash = &report.crashes[0];
    assert_eq!(crash.label, "fatal");
    assert!(crash.stderr.contains("Dynamic error"), "{}", crash.stderr);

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
fn test_reports_a_program_that_never_ran() {
    let suite = Suite {
        declarations: format!("{DECLARATIONS}\nfunc broken()\nbegin\n    nosuchfunc();\nend;\n"),
        comparisons: vec![comparison("unreached", "does_nothing()", "does_nothing()")],
    };
    let error = runner("never_ran")
        .run(&suite)
        .expect_err("a program that does not type check");
    let message = format!("{error:#}");
    assert!(message.contains("did not run"), "{message}");
    assert!(message.contains("Undefined identifier"), "{message}");
}

/// The path an environment variable names, which must be a file.
fn file_from_env(variable: &str) -> PathBuf {
    let value = std::env::var(variable)
        .unwrap_or_else(|_| panic!("{variable} is not set; run the build pipeline"));
    let path = PathBuf::from(value);
    assert!(
        path.is_file(),
        "{variable} names {}, which is not a file; run the build pipeline",
        path.display()
    );
    path
}

/// The ASL files every run type checks, which is the whole bundle.
fn bundle_paths() -> Vec<PathBuf> {
    let dir = PathBuf::from(
        std::env::var("BIASM_ASL_DIR").expect("BIASM_ASL_DIR is not set; run the build pipeline"),
    );
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|err| panic!("reading {}: {err}", dir.display()));
    let mut files: Vec<PathBuf> = entries
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "asl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no ASL in {}", dir.display());
    files
}
