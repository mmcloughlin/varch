//! Differential comparison of ASL calls under the reference interpreter.
//!
//! Each comparison runs two calls from the same initial machine state, and
//! the generated program reports where the machine differs afterwards.
//! `aslref` runs both sides, so nothing here interprets ASL.

mod state;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use anyhow::{Context as _, Result, bail, ensure};
use serde::Deserialize;

use state::{Layout, Place, Randomness, Slot};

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

/// Two calls run from the same initial machine state.
///
/// Each call is ASL without the semicolon.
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
    /// Which machine state both sides start from.
    ///
    /// The caller chooses it rather than the comparison's place in a run,
    /// so a resumed batch runs each comparison on the state it started
    /// with.
    pub state_index: usize,
    pub a: String,
    pub b: String,
}

/// How one side of a comparison ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Termination {
    /// It ran to completion.
    Completed,
    /// It took an exception.
    Exception,
    /// It reached a path the profile does not configure.
    ///
    /// The reference interpreter cannot run one, so both sides stopping
    /// there agree on stopping and on nothing else.
    Unsupported,
}

/// One comparison's verdict, as the harness printed it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verdict {
    pub label: String,
    pub a: Termination,
    pub b: Termination,
    /// Empty on agreement.
    pub differences: Vec<Difference>,
}

impl Verdict {
    /// Reports whether the two sides ended the same way in the same state.
    pub fn agreed(&self) -> bool {
        self.a == self.b && self.differences.is_empty()
    }
}

/// A slot the two sides disagree on, and the value each has in it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difference {
    /// The slot's name, such as `X5` or `NZCV`.
    pub slot: String,
    pub a: Value,
    pub b: Value,
}

/// One side's value for a slot, least significant byte first.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Value(Vec<u8>);

impl Value {
    /// The bytes, least significant first.
    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::LowerHex for Value {
    /// Most significant byte first, prefixed under `{:#x}`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if f.alternate() {
            write!(f, "0x")?;
        }
        for byte in self.0.iter().rev() {
            write!(f, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl fmt::Display for Value {
    /// Hex, since a slot is a bit pattern rather than a number.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:#x}")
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

/// One line of the harness's output.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "event", rename_all = "lowercase")]
enum Event {
    /// The harness reached `main`.
    Start,
    /// The harness answered one comparison.
    Verdict(Verdict),
    /// The harness ran every comparison it was given.
    End,
}

fn parse_event_line(line: &str) -> Result<Event> {
    serde_json::from_str(line).with_context(|| format!("reading an event from {line:?}"))
}

fn parse_events(output: &str) -> Result<Vec<Event>> {
    output
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(parse_event_line)
        .collect()
}

/// What a started stream printed.
#[derive(Debug)]
struct Stream {
    verdicts: Vec<Verdict>,
    /// Whether the harness reached the end of its comparisons.
    ended: bool,
}

impl Stream {
    /// Reads the events following the one that opened the stream.
    fn read(events: &[Event]) -> Result<Stream> {
        let mut stream = Stream {
            verdicts: Vec::new(),
            ended: false,
        };
        for event in events {
            ensure!(!stream.ended, "an event after the stream ended");
            match event {
                Event::Verdict(verdict) => stream.verdicts.push(verdict.clone()),
                Event::End => stream.ended = true,
                Event::Start => bail!("the stream started twice"),
            }
        }
        Ok(stream)
    }
}

/// What one run of the interpreter came to.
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
        let events = parse_events(&String::from_utf8_lossy(&output.stdout))?;
        let Some((Event::Start, rest)) = events.split_first() else {
            ensure!(
                !exited_cleanly,
                "the interpreter exited cleanly without running anything"
            );
            return Ok(Outcome::Unstarted { stderr });
        };

        let stream = Stream::read(rest)?;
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
    /// Fails on a label two comparisons share, or one that cannot be
    /// written into ASL.
    pub fn new(declarations: String, comparisons: Vec<Comparison>) -> Result<Suite> {
        let mut labels = HashSet::new();
        for comparison in &comparisons {
            ensure!(
                !comparison.label.contains(['"', '\\', '\n']),
                "the label {:?} cannot be written into ASL",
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

    /// The files a run shares, in the order they are declared.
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
        // Write the files every batch shares.
        let dir = self.harness_dir();
        if dir.exists() {
            fs::remove_dir_all(&dir).with_context(|| format!("emptying {}", dir.display()))?;
        }
        fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;

        let layout = Layout::new(aarch64_slots());
        let states = suite
            .comparisons
            .iter()
            .map(|comparison| comparison.state_index + 1)
            .max()
            .unwrap_or(0);
        let randomness = Randomness::new(&layout, self.seed, states);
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
        let offset = randomness.offset(comparison.state_index);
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
