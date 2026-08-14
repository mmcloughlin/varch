//! Differential comparison of ASL calls under the reference interpreter.
//!
//! Each comparison runs two calls from the same initial machine state, and
//! the generated program reports where the machine differs afterwards.

mod state;
mod stream;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::fs;
use std::hash::Hasher as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context as _, Result, bail, ensure};
use fnv::FnvHasher;

use state::{Layout, Place, Randomness, Slot};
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
    slots
}

/// A comparison of two ASL calls.
///
/// Two calls run from the same initial machine state.
#[derive(Debug, Clone)]
pub struct Comparison {
    /// The name this comparison is reported under.
    pub label: String,
    /// The group this comparison is skipped with.
    ///
    /// A crash is usually a property of what the group shares rather than
    /// of the comparison that met it first, and each crash costs a whole
    /// run of the interpreter.
    pub group: String,
    /// First side of the comparison.
    ///
    /// Specified as an ASL call (without the semi-colon).
    pub a: String,
    /// Second side of the comparison.
    pub b: String,
}

impl Comparison {
    /// The key its machine state is drawn from.
    ///
    /// A hash of the label rather than a place in the run, so that a
    /// comparison draws the same state whatever it was batched with, and a
    /// disagreement reproduces from a suite holding only itself.
    fn state_key(&self) -> u64 {
        let mut hasher = FnvHasher::default();
        hasher.write(self.label.as_bytes());
        hasher.finish()
    }
}

/// A comparison that stopped the interpreter, leaving no verdict.
#[derive(Debug, Clone)]
pub struct Crash {
    pub label: String,
    pub group: String,
    pub stderr: String,
}

/// What every comparison of a run came to.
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
    /// Reads what one run of the interpreter came to.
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

/// The machine a comparison runs on.
#[derive(Debug, Clone)]
pub struct Machine {
    /// The architecture's ASL, which every run type checks.
    pub sources: Vec<PathBuf>,
    /// Declarations replacing ones the sources already hold, the target
    /// profile among them.
    pub patches: Vec<PathBuf>,
}

/// The program under test, and what to run against it.
///
/// A label names a comparison both in the generated ASL and in the verdict
/// answering it, so a suite holds no two that share one.
#[derive(Debug, Clone)]
pub struct Suite {
    declarations: String,
    comparisons: Vec<Comparison>,
}

impl Suite {
    /// Gathers comparisons against the ASL declaring everything they call.
    ///
    /// Fails on a label two comparisons share, or one written with
    /// anything else.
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

/// A runner for comparisons under the reference interpreter.
///
/// Every comparison ends in a verdict or a crash.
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
    /// A group is never split, so one larger than this gets a batch of its
    /// own.
    const BATCH_COMPARISONS: usize = 500;

    /// The subdirectory a runner writes into.
    const HARNESS_DIR: &'static str = "harness";

    // The files a run shares, in the order they are declared.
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

        let layout = Layout::new(aarch64_slots());
        let randomness = Randomness::new(&layout, self.seed);
        for (name, content) in [
            (
                Self::STATE_FILE,
                format!(
                    "{}\n{}",
                    layout.declarations_asl(),
                    randomness.declarations_asl()
                ),
            ),
            (Self::PRELUDE_FILE, PRELUDE_ASL.to_string()),
            (Self::DECLARATIONS_FILE, suite.declarations.clone()),
            (Self::PATCH_FILE, PATCH_ASL.to_string()),
        ] {
            fs::write(dir.join(name), content).with_context(|| format!("writing {name}"))?;
        }

        // Run each batch.
        let mut report = Report::default();
        for (index, batch) in batches(&suite.comparisons).into_iter().enumerate() {
            report.merge(self.run_batch(&randomness, &batch, index)?);
        }
        Ok(report)
    }

    /// Runs one batch, resuming past any comparison that stops the
    /// interpreter.
    fn run_batch(
        &self,
        randomness: &Randomness,
        batch: &[&Comparison],
        index: usize,
    ) -> Result<Report> {
        let mut report = Report::default();
        let mut remaining: Vec<&Comparison> = batch.to_vec();
        let mut attempt = 0;
        while !remaining.is_empty() {
            // Write and run the comparisons still without an outcome.
            let name = Self::batch_name(index, attempt);
            let path = self.harness_dir().join(&name);
            fs::write(&path, main_function(randomness, &remaining))
                .with_context(|| format!("writing {name}"))?;
            let outcome = self
                .run_aslref(&path)
                .with_context(|| format!("running {name}"))?;

            match outcome {
                Outcome::Unstarted { stderr } => bail!("{name} did not run:\n{stderr}"),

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

                // A run that stopped was running the comparison after its
                // last verdict, and the rest of that comparison's group
                // goes with it.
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
    ///
    /// The harness's own patch goes last, so that it overrides both the
    /// bundle and the machine's.
    fn run_aslref(&self, batch_path: &Path) -> Result<Outcome> {
        let mut command = Command::new(&self.aslref_path);
        command.arg("--version-eac1").args(&self.machine.sources);
        for name in [
            Self::STATE_FILE,
            Self::PRELUDE_FILE,
            Self::DECLARATIONS_FILE,
        ] {
            command.arg(self.harness_dir().join(name));
        }
        command.arg(batch_path);
        for patch in self
            .machine
            .patches
            .iter()
            .chain([&self.harness_dir().join(Self::PATCH_FILE)])
        {
            command.arg("--patch").arg(patch);
        }
        Outcome::read(&command.output().context("running aslref")?)
    }

    /// The directory this runner owns.
    ///
    /// A run writes one file per attempt, so a file an earlier run left
    /// would read as one of this run's. Owning the directory is what makes
    /// emptying it safe.
    fn harness_dir(&self) -> PathBuf {
        self.work_dir.join(Self::HARNESS_DIR)
    }

    /// The file one attempt at a batch is written to.
    ///
    /// The number appears only on a retry, so a crash shows in a directory
    /// listing.
    fn batch_name(index: usize, attempt: usize) -> String {
        if attempt == 0 {
            format!("batch-{index}.asl")
        } else {
            format!("batch-{index}-retry-{attempt}.asl")
        }
    }
}

/// Checks that each verdict answers the comparison it was asked about.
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

/// The comparisons of a run, batched so that no group is split.
///
/// A crash takes the rest of its group with it, so the batch that meets a
/// crash must hold the whole group.
fn batches(comparisons: &[Comparison]) -> Vec<Vec<&Comparison>> {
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
            Some(batch) if batch.len() + group.len() <= Runner::BATCH_COMPARISONS => {
                batch.extend(group);
            }
            _ => batches.push(group),
        }
    }
    batches
}

/// The `main` running every comparison, each from its own initial state.
fn main_function(randomness: &Randomness, comparisons: &[&Comparison]) -> String {
    let mut out = String::from("func main() => integer\nbegin\n");
    out.push_str("    var a : Side;\n");
    out.push_str("    var b : Side;\n");
    out.push_str("    EmitStart();\n");
    for comparison in comparisons {
        let offset = randomness.offset(comparison.state_key());
        writeln!(out, "\n    // {}", comparison.label).expect("writing to a string");
        write_side(&mut out, offset, "a", &comparison.a);
        write_side(&mut out, offset, "b", &comparison.b);
        writeln!(out, "    EmitVerdict(\"{}\", a, b);", comparison.label)
            .expect("writing to a string");
    }
    out.push_str("\n    EmitEnd();\n    return 0;\nend;\n");
    out
}

fn write_side(out: &mut String, offset: usize, name: &str, call: &str) {
    // An exception other than `UnsupportedException` is an ending the
    // pseudocode reached, the architecture's own undefined path included.
    writeln!(
        out,
        concat!(
            "    MachineState() = SnapshotAt({offset});\n",
            "    {name}.termination = Termination_Completed;\n",
            "    try\n",
            "        {call};\n",
            "    catch\n",
            "        when e : UnsupportedException => {name}.termination = Termination_Unsupported;\n",
            "        otherwise => {name}.termination = Termination_Exception;\n",
            "    end;\n",
            "    {name}.state = MachineState();"
        ),
        offset = offset,
        name = name,
        call = call
    )
    .expect("writing to a string");
}
