//! Tests the demo compiler against the BPF conformance suite.
//!
//! Each program is a test, skipped when it is unsupported or cannot run.

use std::env;

use anyhow::{Context, Result, bail};
use bpf_conformance::{Suite, Test};
use jitdemo_conformance::compiled::Compiled;
use jitdemo_conformance::harness::Harness;
use jitdemo_conformance::runner::{Exit, Runner};
use libtest_mimic::{Arguments, Completion, Failed, Trial};

/// The runner each program's executable runs under.
///
/// QEMU on an Armv8.0 core, so that an instruction from a later extension
/// faults rather than runs.
const RUNNER: [&str; 3] = ["qemu-aarch64", "-cpu", "cortex-a57"];

fn main() -> Result<()> {
    let arguments = Arguments::from_args();
    let path = env::var_os("BIASM_BPF_CONFORMANCE_PATH")
        .context("BIASM_BPF_CONFORMANCE_PATH is not set")?;
    let suite = Suite::read(path)?;

    // One test per program.
    let trials = suite.tests().iter().cloned().map(|test| {
        Trial::ignorable_test(test.name.clone(), move || {
            check_program(&test).map_err(|err| Failed::from(format!("{err:#}")))
        })
    });
    libtest_mimic::run(&arguments, trials.collect()).exit()
}

/// Reports whether strict mode is enabled.
fn in_strict_mode() -> bool {
    env::var_os("BIASM_STRICT").is_some_and(|value| !value.is_empty())
}

/// Check a conformance program.
///
/// A program is skipped, with the reason, when it is unsupported or when the
/// runner is missing outside strict mode.
fn check_program(test: &Test) -> Result<Completion> {
    // Compile the program, or say why it is skipped.
    let compiled = match Compiled::new(&test.program) {
        Ok(compiled) => compiled,
        Err(skip) => return Ok(Completion::ignored_with(skip)),
    };

    // Find the runner.
    //
    // A missing runner fails the test in strict mode, and otherwise skips it.
    let runner = match Runner::new(RUNNER) {
        Ok(runner) => runner,
        Err(err) if in_strict_mode() => return Err(err.context("strict mode requires the runner")),
        Err(err) => return Ok(Completion::ignored_with(format!("{err:#}"))),
    };

    // Run its code in the harness over its memory.
    let harness = Harness::new()?;
    let exit = runner.run(&harness.executable(&compiled.code, &test.memory)?)?;

    // Compare its result with the suite's.
    //
    // The compiler keeps BPF's `r0` in `x0`.
    match exit {
        Exit::Returned(snapshot) if snapshot.x0 == test.result => Ok(Completion::Completed),
        exit => bail!(failure_message(test, &exit, &compiled)),
    }
}

/// The message for a failed test.
fn failure_message(test: &Test, exit: &Exit, compiled: &Compiled) -> String {
    // How the run ended.
    let expected = test.result;
    let mut lines = match exit {
        Exit::Returned(snapshot) => {
            vec![format!("expected {expected:#x}, got {:#x}", snapshot.x0)]
        }
        Exit::Crashed(crash) => {
            let mut lines = vec![format!(
                "expected {expected:#x}, crashed with {}",
                crash.status
            )];
            let stderr = crash.stderr.trim();
            if !stderr.is_empty() {
                lines.push(format!("stderr: {stderr}"));
            }
            lines
        }
    };

    // The program with its memory and code.
    lines.push(format!("program: {:?}", compiled.program));
    if !test.memory.is_empty() {
        let memory: Vec<String> = test
            .memory
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        lines.push(format!("memory: {}", memory.join(" ")));
    }
    let code: Vec<String> = compiled
        .code
        .iter()
        .map(|word| format!("{word:08x}"))
        .collect();
    lines.push(format!("code: {}", code.join(" ")));
    lines.join("\n")
}
