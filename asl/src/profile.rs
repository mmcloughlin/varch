//! The configuration of Arm's pseudocode that defines the target machine.
//!
//! The state it fixes is a table, so that one description serves two readers.
//! A specializer reads the values from the table directly. The ASL that sets
//! the same state is generated from it, for the reference implementation to
//! run (see [`crate::differential`]).

use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use indexmap::IndexMap;
use serde::Deserialize;

use crate::ast::{BitVector, Identifier, Literal};
use crate::program::Program;

/// The target machine profile's files.
#[derive(Debug, Clone)]
pub struct Profile {
    dir: PathBuf,
}

impl Profile {
    pub fn new(dir: PathBuf) -> Profile {
        Profile { dir }
    }

    /// The target state table.
    pub fn state_table(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    /// The ASL generated from the state table.
    pub fn state(&self) -> PathBuf {
        self.dir.join("sources").join("state.asl")
    }

    /// The target machine as the reference runs it, without the overrides.
    pub fn machine(&self, pseudocode: Vec<PathBuf>) -> Result<Machine> {
        let mut sources = pseudocode;
        sources.extend(self.asl_files("sources")?);
        Ok(Machine {
            sources,
            patches: self.asl_files("patches")?,
        })
    }

    /// The ASL files in one of the profile's directories, sorted.
    fn asl_files(&self, name: &str) -> Result<Vec<PathBuf>> {
        let dir = self.dir.join(name);
        let mut files = Vec::new();
        for entry in fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))? {
            let path = entry
                .with_context(|| format!("reading {}", dir.display()))?
                .path();
            if path.extension().is_some_and(|extension| extension == "asl") {
                files.push(path);
            }
        }
        files.sort();
        Ok(files)
    }
}

/// The machine the reference implementation runs.
#[derive(Debug, Clone)]
pub struct Machine {
    /// The architecture's ASL, which every run type checks.
    pub sources: Vec<PathBuf>,
    /// Declarations replacing ones the sources already hold, the target
    /// profile among them.
    pub patches: Vec<PathBuf>,
}

impl Machine {
    /// The arguments for `aslref` to run the machine.
    ///
    /// A patch replaces declarations in the files named before it, so every
    /// patch follows every source.
    pub fn aslref_args(&self) -> Vec<OsString> {
        let mut args = vec![OsString::from("--version-eac1")];
        for source in &self.sources {
            args.push(source.into());
        }
        for patch in &self.patches {
            args.push("--patch".into());
            args.push(patch.into());
        }
        args
    }
}

/// Configuration of state fixed by the target machine.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TargetState {
    /// Each piece of state the profile sets, in the order it is described.
    pub states: IndexMap<Identifier, State>,
}

impl TargetState {
    /// Read the target state from the table describing it.
    pub fn open(path: &Path) -> Result<TargetState> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        serde_json::from_reader(BufReader::new(file))
            .with_context(|| format!("reading {}", path.display()))
    }

    /// ASL for a function that applies this target state's settings.
    pub fn asl(&self) -> String {
        let mut out =
            format!("{GENERATED_HEADER}\n\n{HEADER_COMMENT}func {PROCEDURE_NAME}()\nbegin\n");
        for (index, (name, state)) in self.states.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&state.asl(name));
        }
        out.push_str("end;\n");
        out
    }
}

/// One piece of state the profile sets.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// Arm's description of the state.
    pub description: String,
    /// How the profile sets it.
    #[serde(flatten)]
    pub settings: Settings,
}

impl State {
    /// ASL setting the named state.
    fn asl(&self, name: &str) -> String {
        format!(
            "{}{COMMENT_PREFIX}\n{}",
            wrap_comment_paragraph(&self.description),
            self.settings.asl(name)
        )
    }
}

/// How the profile sets one piece of state.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Settings {
    /// The whole of it.
    Whole(Setting),
    /// Named fields of it.
    Fields(IndexMap<Identifier, Setting>),
}

impl Settings {
    /// ASL setting the named state.
    fn asl(&self, state: &str) -> String {
        match self {
            Settings::Whole(setting) => setting.asl(state),
            // One field is written on its own, since the bracketed form takes
            // two or more and `x.[f]` does not parse.
            Settings::Fields(fields) => fields
                .iter()
                .map(|(field, setting)| setting.asl(&format!("{state}.{field}")))
                .collect(),
        }
    }
}

/// What a piece of state is set to and why.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Setting {
    /// What it is set to.
    pub value: Value,
    /// What it sets and what the value means.
    pub description: String,
    /// Why the target machine is in this state.
    ///
    /// Each entry is a paragraph.
    pub reason: Vec<String>,
}

impl Setting {
    /// ASL setting a place beneath its description and reasoning.
    fn asl(&self, place: &str) -> String {
        let paragraphs: Vec<&str> = [self.description.as_str()]
            .into_iter()
            .chain(self.reason.iter().map(String::as_str))
            .collect();
        format!(
            "{}    {place} = {};\n",
            comment_paragraphs(&paragraphs),
            self.value.asl()
        )
    }
}

/// What a setting sets its state to.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Value {
    /// A bitvector literal, in the ASL naming it.
    Bits(BitVector),
    /// A boolean.
    Bool(bool),
    /// A named constant, as `EL0` names `'00'`.
    Constant(Identifier),
}

impl Value {
    /// The literal this value denotes.
    pub fn literal(&self, program: &Program) -> Result<Literal> {
        match self {
            Value::Bits(bits) => Ok(Literal::BitVector(bits.clone())),
            Value::Bool(flag) => Ok(Literal::Bool(*flag)),
            Value::Constant(name) => program
                .constant(name)
                .cloned()
                .with_context(|| format!("the program declares no constant {name}")),
        }
    }

    /// The ASL naming this value.
    fn asl(&self) -> String {
        match self {
            Value::Bits(bits) => bits.to_string(),
            Value::Bool(true) => "TRUE".to_string(),
            Value::Bool(false) => "FALSE".to_string(),
            Value::Constant(name) => name.clone(),
        }
    }
}

/// Code-generation warning header.
const GENERATED_HEADER: &str =
    concat!("// Code @generated by `", module_path!(), "`. DO NOT EDIT.");

/// What the generated file says it is.
const HEADER_COMMENT: &str = "\
// The state the target machine executes in.
//
// Specializing instruction pseudocode into semantics assumes this state, and
// the differential test harness runs this function before every comparison.
//
// Each comment opens with Arm's own description.
";

/// The function the generated ASL declares, which the harness prelude calls by
/// this name.
const PROCEDURE_NAME: &str = "EnterTargetState";

/// What opens a comment line in the function body.
const COMMENT_PREFIX: &str = "    //";

/// Render multiple paragraphs of text as a wrapped ASL comment.
fn comment_paragraphs(paragraphs: &[&str]) -> String {
    let mut out = String::new();
    for (index, paragraph) in paragraphs.iter().enumerate() {
        if index > 0 {
            writeln!(out, "{COMMENT_PREFIX}").expect("writing to a string");
        }
        out.push_str(&wrap_comment_paragraph(paragraph));
    }
    out
}

/// Render a paragraph of text as a wrapped ASL comment.
fn wrap_comment_paragraph(text: &str) -> String {
    const WIDTH: usize = 80;

    let mut out = String::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && COMMENT_PREFIX.len() + 1 + line.len() + 1 + word.len() > WIDTH {
            writeln!(out, "{COMMENT_PREFIX} {line}").expect("writing to a string");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    writeln!(out, "{COMMENT_PREFIX} {line}").expect("writing to a string");
    out
}
