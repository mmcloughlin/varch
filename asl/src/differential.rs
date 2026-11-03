//! Differential comparison of ASL calls under the reference interpreter.
//!
//! Each comparison runs two calls from the same initial machine state and
//! checks if the machine differs afterwards.

mod state;
mod stream;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context as _, Result, bail, ensure};
use rand::rngs::StdRng;
use rand_seeder::Seeder;

use crate::profile::Machine;

use state::{Layout, Place, Slot, Snapshot};
use stream::Stream;

pub use stream::{Difference, Termination, Value, Verdict};

const PRELUDE_ASL: &str = include_str!("differential/prelude.asl");
const PATCH_ASL: &str = include_str!("differential/patch.asl");

/// The machine state every comparison starts from and compares.
fn aarch64_slots() -> Vec<Slot> {
    let mut slots: Vec<Slot> = (0..31)
        .map(|index| {
            Slot::new(
                format!("X{index}"),
                64,
                Place::Accessor {
                    name: "X",
                    index: Some(index),
                },
            )
        })
        .collect();
    slots.push(Slot::new(
        "SP",
        64,
        Place::Accessor {
            name: "SP",
            index: None,
        },
    ));
    // The SIMD&FP registers, written to the array directly.
    //
    // This bypasses the `V` setter, which significantly slows down differential
    // tests. Only the low 128 bits are written and compared, and without SVE or
    // SME nothing reads the bits above them.
    slots.extend((0..32).map(|index| {
        Slot::new(
            format!("V{index}"),
            128,
            Place::Element { base: "_Z", index },
        )
    }));
    slots.push(Slot::new("PC", 64, Place::Global("_PC")));
    slots.push(Slot::new(
        "NZCV",
        4,
        Place::Fields {
            base: "PSTATE",
            fields: &["N", "Z", "C", "V"],
        },
    ));
    slots.push(Slot::new(
        "EventRegister",
        1,
        Place::Global("EventRegister"),
    ));
    slots.push(Slot::new("BTypeNext", 2, Place::Global("BTypeNext")));
    slots.push(Slot::new("BranchTaken", 1, Place::Boolean("BranchTaken")));
    slots
}

/// A comparison of two ASL calls.
///
/// Two calls run from the same initial machine state.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// The name this comparison is reported under.
    pub label: String,
    /// The group this comparison belongs to.
    ///
    /// Groupings are arbitrary string keys, but are supposed to capture when
    /// comparisons test similar behavior, such that a crash in one likely means
    /// a crash in the others. The runner will skip the remainder of a group
    /// when one of its comparisons has crashed.
    pub group: String,
    /// First side of the comparison.
    ///
    /// Specified as an ASL statement (without the semi-colon). Typically, this
    /// will be a call statement.
    pub a: String,
    /// Second side of the comparison.
    pub b: String,
}

/// A comparison that crashed the interpreter, leaving no verdict.
#[derive(Debug, Clone)]
pub struct Crash {
    pub label: String,
    pub group: String,
    pub stderr: String,
}

/// How every comparison in a run ended.
///
/// A crash skips the remaining comparisons in its group, so they appear in
/// neither list and the two together can be shorter than the suite.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub verdicts: Vec<Verdict>,
    pub crashes: Vec<Crash>,
}

impl Report {
    fn merge(&mut self, other: Report) {
        self.verdicts.extend(other.verdicts);
        self.crashes.extend(other.crashes);
    }
}

/// The outcome of one interpreter run on a batch of comparisons.
#[derive(Debug)]
enum Outcome {
    /// The program did not reach `main`, so no comparisons ran.
    Unstarted { stderr: String },
    /// Every comparison in the program ran.
    Completed { verdicts: Vec<Verdict> },
    /// The interpreter stopped after the verdicts it printed.
    Stopped {
        verdicts: Vec<Verdict>,
        stderr: String,
    },
}

impl Outcome {
    /// Analyze process output to determine the outcome of an interpreter run.
    ///
    /// Type checking precedes `main`, so a program that does not compile
    /// prints nothing at all. The exit status must agree with what was
    /// printed, and a disagreement is a fault rather than an outcome.
    fn read(output: &Output) -> Result<Outcome> {
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        let exited_cleanly = output.status.success();
        let Some(stream) = Stream::read(&String::from_utf8_lossy(&output.stdout))? else {
            ensure!(
                !exited_cleanly,
                "the interpreter exited cleanly without running anything"
            );
            return Ok(Outcome::Unstarted { stderr });
        };

        match (stream.ended, exited_cleanly) {
            (true, true) => Ok(Outcome::Completed {
                verdicts: stream.verdicts,
            }),
            (false, false) => Ok(Outcome::Stopped {
                verdicts: stream.verdicts,
                stderr,
            }),
            (true, false) => {
                bail!("the stream ended but the interpreter exited with an error:\n{stderr}")
            }
            (false, true) => bail!("the interpreter exited cleanly but the stream did not end"),
        }
    }
}

/// The program under test, and what to run against it.
#[derive(Debug, Clone)]
pub struct Suite {
    declarations: String,
    comparisons: Vec<Comparison>,
}

impl Suite {
    /// Define a suite of comparisons.
    ///
    /// Declarations are ASL code referenced by the comparisons.
    pub fn new(declarations: String, comparisons: Vec<Comparison>) -> Result<Suite> {
        let mut labels = HashSet::new();
        for comparison in &comparisons {
            ensure!(
                comparison.label.chars().all(is_label_char),
                "the label {:?} may only hold letters, digits and _-./",
                comparison.label
            );
            ensure!(
                labels.insert(comparison.label.as_str()),
                "two comparisons share the label {:?}",
                comparison.label
            );
        }
        Ok(Suite {
            declarations,
            comparisons,
        })
    }

    /// The comparisons it runs.
    pub fn comparisons(&self) -> &[Comparison] {
        &self.comparisons
    }
}

/// Characters a label may be written with.
fn is_label_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/')
}

/// A differential test runner for comparisons under the reference interpreter.
#[derive(Debug)]
pub struct Runner {
    aslref_path: PathBuf,
    machine: Machine,
    /// Where the harness directory is created.
    work_dir: PathBuf,
    /// Random seed the machine states are drawn from.
    seed: u64,
}

impl Runner {
    /// Target number of comparisons in one generated program.
    ///
    /// Groups are never split, so a group larger than this becomes a batch
    /// of its own.
    ///
    /// Each batch begins with the interpreter type checking the whole
    /// machine, so larger batches mean fewer type checks.
    const BATCH_COMPARISONS: usize = 4096;

    // The files a run shares.
    const STATE_FILE: &'static str = "state.asl";
    const PRELUDE_FILE: &'static str = "prelude.asl";
    const DECLARATIONS_FILE: &'static str = "declarations.asl";
    const PATCH_FILE: &'static str = "patch.asl";

    pub fn new(aslref_path: PathBuf, machine: Machine, work_dir: PathBuf, seed: u64) -> Runner {
        Runner {
            aslref_path,
            machine,
            work_dir,
            seed,
        }
    }

    /// Runs every comparison in the suite, batching and resuming.
    pub fn run(&self, suite: &Suite) -> Result<Report> {
        // Setup a fresh harness working directory.
        let dir = self.harness_dir();
        if dir.exists() {
            fs::remove_dir_all(&dir).with_context(|| format!("emptying {}", dir.display()))?;
        }
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;

        // Write ASL files common to every batch.
        let layout = Layout::new(aarch64_slots());
        for (name, content) in [
            (Self::STATE_FILE, layout.declarations_asl()),
            (Self::PRELUDE_FILE, PRELUDE_ASL.to_string()),
            (Self::DECLARATIONS_FILE, suite.declarations.clone()),
            (Self::PATCH_FILE, PATCH_ASL.to_string()),
        ] {
            fs::write(dir.join(name), content).with_context(|| format!("writing {name}"))?;
        }

        // Run each batch.
        let mut report = Report::default();
        for (index, batch) in comparison_batches(&suite.comparisons, Self::BATCH_COMPARISONS)
            .into_iter()
            .enumerate()
        {
            report.merge(self.run_batch(&layout, &batch, index)?);
        }
        Ok(report)
    }

    /// Runs one batch, resuming past any comparison that stops the
    /// interpreter.
    fn run_batch(&self, layout: &Layout, batch: &[&Comparison], index: usize) -> Result<Report> {
        let mut report = Report::default();
        let mut remaining: Vec<&Comparison> = batch.to_vec();
        let mut attempt = 0;
        while !remaining.is_empty() {
            // Write and run the comparisons still without an outcome.
            let name = Self::batch_name(index, attempt);
            let path = self.harness_dir().join(&name);
            fs::write(&path, main_function(layout, self.seed, &remaining))
                .with_context(|| format!("writing {name}"))?;
            let outcome = self
                .run_aslref(&path)
                .with_context(|| format!("running {name}"))?;

            match outcome {
                Outcome::Unstarted { stderr } => bail!("{name} did not start:\n{stderr}"),

                // A run that ended covered every comparison it was given.
                Outcome::Completed { verdicts } => {
                    check_answers(&name, &verdicts, &remaining)?;
                    ensure!(
                        verdicts.len() == remaining.len(),
                        "{name} ended after {} of {} comparisons",
                        verdicts.len(),
                        remaining.len()
                    );
                    report.verdicts.extend(verdicts);
                    return Ok(report);
                }

                // A run that stopped was running the comparison after its last
                // verdict, and the rest of that comparison's group goes with
                // it.
                Outcome::Stopped { verdicts, stderr } => {
                    check_answers(&name, &verdicts, &remaining)?;
                    let reached = verdicts.len();
                    let Some(&crashed) = remaining.get(reached) else {
                        bail!("{name} stopped after every verdict:\n{stderr}");
                    };
                    report.verdicts.extend(verdicts);
                    report.crashes.push(Crash {
                        label: crashed.label.clone(),
                        group: crashed.group.clone(),
                        stderr,
                    });
                    remaining = remaining[reached + 1..]
                        .iter()
                        .copied()
                        .filter(|comparison| comparison.group != crashed.group)
                        .collect();
                }
            }
            attempt += 1;
        }
        Ok(report)
    }

    /// Runs one batch's generated program under the interpreter.
    fn run_aslref(&self, batch_path: &Path) -> Result<Outcome> {
        // Add the harness and the batch to the machine's files.
        let dir = self.harness_dir();
        let mut machine = self.machine.clone();
        for name in [
            Self::STATE_FILE,
            Self::PRELUDE_FILE,
            Self::DECLARATIONS_FILE,
        ] {
            machine.sources.push(dir.join(name));
        }
        machine.sources.push(batch_path.to_path_buf());
        machine.patches.push(dir.join(Self::PATCH_FILE));

        // Run the interpreter and analyze its output.
        let output = Command::new(&self.aslref_path)
            .args(machine.aslref_args())
            .output()
            .context("running aslref")?;
        Outcome::read(&output)
    }

    fn harness_dir(&self) -> PathBuf {
        self.work_dir.join("harness")
    }

    fn batch_name(index: usize, attempt: usize) -> String {
        if attempt == 0 {
            format!("batch-{index}.asl")
        } else {
            format!("batch-{index}-retry-{attempt}.asl")
        }
    }
}

/// Checks that verdicts correspond to the comparisons asked for.
fn check_answers(name: &str, verdicts: &[Verdict], asked: &[&Comparison]) -> Result<()> {
    ensure!(
        verdicts.len() <= asked.len(),
        "{name} printed {} verdicts for {} comparisons",
        verdicts.len(),
        asked.len()
    );
    for (verdict, comparison) in verdicts.iter().zip(asked) {
        ensure!(
            verdict.label == comparison.label,
            "{name} answered {} where {} was asked",
            verdict.label,
            comparison.label
        );
    }
    Ok(())
}

/// Divide comparisons into batches, keeping groups together.
fn comparison_batches(
    comparisons: &[Comparison],
    target_batch_size: usize,
) -> Vec<Vec<&Comparison>> {
    // Gather each group's comparisons, keeping the order they arrived in.
    let mut order: Vec<&str> = Vec::new();
    let mut grouped: HashMap<&str, Vec<&Comparison>> = HashMap::new();
    for comparison in comparisons {
        let group = grouped.entry(comparison.group.as_str()).or_default();
        if group.is_empty() {
            order.push(comparison.group.as_str());
        }
        group.push(comparison);
    }

    // Fill each batch with whole groups, up to the target size.
    let mut batches: Vec<Vec<&Comparison>> = Vec::new();
    for name in order {
        let group = grouped.remove(name).expect("a group that was gathered");
        match batches.last_mut() {
            Some(batch) if batch.len() + group.len() <= target_batch_size => {
                batch.extend(group);
            }
            _ => batches.push(group),
        }
    }
    batches
}

/// Generate a `main` function for running a batch of comparisons, each from its
/// own initial state.
fn main_function(layout: &Layout, seed: u64, comparisons: &[&Comparison]) -> String {
    let mut out = String::from("func main() => integer\nbegin\n");
    out.push_str("    var a : Side;\n");
    out.push_str("    var b : Side;\n");
    out.push_str("    var state : Snapshot;\n");
    out.push_str("    EmitStart();\n");
    for comparison in comparisons {
        writeln!(out, "\n    // {}", comparison.label).expect("writing to a string");
        writeln!(
            out,
            "    state = {};",
            snapshot(layout, seed, &comparison.label).asl()
        )
        .expect("writing to a string");
        write_side(&mut out, "a", &comparison.a);
        write_side(&mut out, "b", &comparison.b);
        writeln!(out, "    EmitVerdict(\"{}\", a, b);", comparison.label)
            .expect("writing to a string");
    }
    out.push_str("\n    EmitEnd();\n    return 0;\nend;\n");
    out
}

/// The state a comparison starts from.
///
/// The snapshot is drawn deterministically from the seed and the comparison's
/// label, so the same comparison always gets the same state regardless of
/// where it appears in a batch, and a single comparison can be reproduced in
/// isolation.
fn snapshot(layout: &Layout, seed: u64, label: &str) -> Snapshot {
    let mut rng: StdRng = Seeder::from((seed, label)).into_rng();
    layout.random_snapshot(&mut rng)
}

fn write_side(out: &mut String, name: &str, stmt: &str) {
    // An exception other than `UnsupportedException` is an ending the
    // pseudocode reached, the architecture's own undefined path included.
    writeln!(
        out,
        concat!(
            "    MachineState() = state;\n",
            "    {name}.termination = Termination_Completed;\n",
            "    try\n",
            "        {stmt};\n",
            "    catch\n",
            "        when e : UnsupportedException => {name}.termination = Termination_Unsupported;\n",
            "        otherwise => {name}.termination = Termination_Exception;\n",
            "    end;\n",
            "    {name}.state = MachineState();"
        ),
        name = name,
        stmt = stmt
    )
    .expect("writing to a string");
}
