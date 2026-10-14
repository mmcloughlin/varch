//! Configuration for semantics generation: what to do with each call.
//!
//! Which subprograms the semantics keep as calls is a design decision rather
//! than something derived from the pseudocode, so it is configuration this
//! crate carries, and moving a name between policies is a one-line change.
//!
//! A hand-written subsystem is named by every subprogram reachable from its
//! entry points rather than by the entry points alone. `EndOfDecode` is left
//! out for that reason: it dispatches on its argument to `ExecuteAsNOP`,
//! `Undefined` or nothing, so a call to it says nothing about whether the path
//! ends. Its callers pass the reason as a literal, so inlining lets the case
//! evaluate and the traversal reaches `Undefined`, where the path ends.

use std::collections::HashMap;

use anyhow::{Context as _, Result, bail, ensure};
use asl::ast::SubprogramType;
use asl::program::{Program, Resolution};
use strum::{EnumString, IntoStaticStr, VariantArray};

/// The hand-written subsystems, as the general instructions reach them.
const BOUNDARY_NAMES: &[&str] = &[
    // The general-purpose registers and the stack pointer. Reading the program
    // counter translates, since its accessor's body is a read and nothing else.
    "X",
    "SP",
    // Ending an instruction, and the choices left unpredictable.
    "BranchTargetCheck",
    "EndOfInstruction",
    "ConstrainUnpredictable",
    "ConstrainUnpredictableBits",
    "ConstrainUnpredictableBool",
    "ConstrainUnpredictableInteger",
    // Memory, where translation stops.
    "Mem",
    "MemAtomic",
    "MemAtomicRCW",
    "MemLoad64B",
    "MemStore64B",
    "MemStore64BWithRet",
    "MemStore64BWithRetStatus",
    "AArch64_ExclusiveMonitorsPass",
    "AArch64_SetExclusiveMonitors",
    // Choices the machine makes that the architecture does not. Each takes the
    // choice's name as a string, so what it returns is a property of the target
    // rather than of the pseudocode.
    "ImpDef",
    "ImpDefBit",
    "ImpDefBits",
    "ImpDefBool",
    "ImpDefInt",
    "Unimplemented",
    "UnimplementedIDRegister",
    // Waiting for an interrupt, which enters exception levels beyond the target
    // profile.
    "Hint_WFI",
    // The access descriptor, which is memory's own structure. Translating one
    // leads through the memory partitioning machinery, which is well beyond
    // what a specification is meant to carry.
    "CreateAccDescA32LSMD",
    "CreateAccDescAcqRel",
    "CreateAccDescASIMD",
    "CreateAccDescASIMDAcqRel",
    "CreateAccDescAT",
    "CreateAccDescAtomicOp",
    "CreateAccDescDC",
    "CreateAccDescDCZero",
    "CreateAccDescExLDST",
    "CreateAccDescFPAtomicOp",
    "CreateAccDescGCS",
    "CreateAccDescGCSSS1",
    "CreateAccDescGPR",
    "CreateAccDescGPTW",
    "CreateAccDescHACDBS",
    "CreateAccDescHDBSS",
    "CreateAccDescIC",
    "CreateAccDescIFetch",
    "CreateAccDescLDAcqPC",
    "CreateAccDescLDGSTG",
    "CreateAccDescLOR",
    "CreateAccDescLS64",
    "CreateAccDescMOPS",
    "CreateAccDescNV2",
    "CreateAccDescRCW",
    "CreateAccDescS1TTW",
    "CreateAccDescS2TTW",
    "CreateAccDescSME",
    "CreateAccDescSPE",
    "CreateAccDescSTGMOPS",
    "CreateAccDescSVE",
    "CreateAccDescSVEFF",
    "CreateAccDescSVENF",
    "CreateAccDescTRBE",
    "CreateAccDescTTEUpdate",
    "NewAccDesc",
];

/// The subprogram the architecture calls where an encoding is not an
/// instruction.
pub(crate) const UNDEFINED_NAME: &str = "Undefined";

/// An operation the emitter renders itself rather than translating.
///
/// Two kinds sit here for two reasons. The first are primitives with no ASL
/// body worth reading, such as `UInt`. The second are the standard library's
/// operations on bitvectors, whose bodies split a value at a position taken
/// from an argument; where that argument is known only at runtime, inlining
/// produces a width that is not a literal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, EnumString, IntoStaticStr, VariantArray)]
pub enum Primitive {
    UInt,
    SInt,
    Len,
    IsZero,
    IsOnes,
    IsZeroBit,
    Zeros,
    Ones,
    BitCount,
    Abs,
    Min,
    Max,
    HighestSetBit,
    LowestSetBit,
    #[strum(serialize = "HighestSetBitNZ")]
    HighestSetBitNz,
    #[strum(serialize = "LowestSetBitNZ")]
    LowestSetBitNz,
    ZeroExtend,
    SignExtend,
    Replicate,
    Reverse,
    // A helper whose widths depend on an argument known only at runtime, so
    // inlining it produces a width that is not a literal.
    DecodeBitMasks,
    #[strum(serialize = "LSL")]
    Lsl,
    #[strum(serialize = "LSR")]
    Lsr,
    #[strum(serialize = "ASR")]
    Asr,
    #[strum(serialize = "ROR")]
    Ror,
}

impl Primitive {
    /// The name as the source writes it.
    pub fn name(self) -> &'static str {
        self.into()
    }
}

/// The functions whose calls are split on one of their arguments.
const SPLIT: &[(&str, Split)] = &[
    // The extend type decides the width the register is read at.
    (
        "ExtendReg",
        Split {
            argument: "exttype",
        },
    ),
];

/// What specialization does with a call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Policy {
    /// A hand-written subsystem. The call stays, and something outside this
    /// pipeline says what it means.
    Boundary,
    /// An operation the emitter renders itself rather than from its ASL body.
    /// The call stays unless its arguments are known, in which case it evaluates.
    Primitive(Primitive),
    /// Ordinary pseudocode, translated by inlining the callee's body.
    Inline,
    /// Ordinary pseudocode whose widths depend on the value of one argument.
    /// Where that argument is not known at the call, the body is inlined once
    /// per value it can take.
    Split(Split),
    /// The architecture's answer where an encoding is not an instruction.
    /// The call becomes a statement of its own, and the path ends there.
    Undefined,
}

/// The split of a function's calls on one of its arguments.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    /// The argument whose values the dispatch tests.
    pub argument: &'static str,
}

/// The configuration specialization consults at every call.
#[derive(Debug, Clone)]
pub struct PolicyTable {
    policies: HashMap<&'static str, Policy>,
}

impl PolicyTable {
    /// The table this crate carries, checked against a program.
    pub fn checked(program: &Program) -> Result<PolicyTable> {
        let boundary = BOUNDARY_NAMES.iter().map(|name| (*name, Policy::Boundary));
        let primitive = Primitive::VARIANTS
            .iter()
            .map(|op| (op.name(), Policy::Primitive(*op)));
        let undefined = std::iter::once((UNDEFINED_NAME, Policy::Undefined));
        let split = SPLIT
            .iter()
            .map(|(name, split)| (*name, Policy::Split(*split)));
        PolicyTable::from_policies(
            boundary.chain(primitive).chain(undefined).chain(split),
            program,
        )
    }

    /// The table a list of names and their policies describes, checked
    /// against a program.
    fn from_policies(
        listed: impl IntoIterator<Item = (&'static str, Policy)>,
        program: &Program,
    ) -> Result<PolicyTable> {
        let mut policies = HashMap::new();
        for (name, policy) in listed {
            check_source_name(program, name)?;
            if let Policy::Split(split) = policy {
                check_split(program, name, split.argument)
                    .with_context(|| format!("split {name} on {}", split.argument))?;
            }
            if policies.insert(name, policy).is_some() {
                bail!("the table lists {name} more than once");
            }
        }
        Ok(PolicyTable { policies })
    }

    /// What to do with a call to a name as written in the source.
    pub fn policy(&self, name: &str) -> Policy {
        self.policies.get(name).copied().unwrap_or(Policy::Inline)
    }
}

/// Check that a name the table lists is one written in the source.
///
/// A name the program does not declare falls through to [`Policy::Inline`], so
/// a subsystem would be inlined instead of kept as a call.
fn check_source_name(program: &Program, name: &str) -> Result<()> {
    let Some(resolution) = program.resolve(name) else {
        bail!("the table lists {name}, which declares no subprogram");
    };
    if resolution.name() != name {
        bail!(
            "the table lists {name}, which is an overload of {}",
            resolution.name()
        );
    }
    Ok(())
}

/// Check that a split can be applied to a function argument.
///
/// Only enumeration arguments can be split. The function must be defined once,
/// without overloads.
fn check_split(program: &Program, name: &str, argument: &str) -> Result<()> {
    if let Some(Resolution::Overloaded(_)) = program.resolve(name) {
        bail!("overloaded");
    }
    let Some(func) = program.func(name) else {
        bail!("not declared");
    };
    ensure!(
        func.subprogram_type == SubprogramType::Function,
        "not a function"
    );
    let Some(declared) = func.args.iter().find(|declared| declared.name == argument) else {
        bail!("no such argument");
    };
    let labels = declared
        .ty
        .as_named()
        .and_then(|ty| program.enum_labels(ty));
    ensure!(labels.is_some(), "not an enumeration");
    Ok(())
}

#[cfg(test)]
mod tests {
    use asl::program::Program;
    use serde_json::{Value, json};

    use super::{Policy, PolicyTable, Primitive, Split};

    /// A subprogram of the given name, with an empty body.
    fn func(name: &str) -> Value {
        json!({"func": {
            "name": name,
            "parameters": [],
            "args": [],
            "body": {"asl": "pass"},
            "return_type": null,
            "subprogram_type": "procedure",
            "recurse_limit": null,
            "qualifier": null,
            "override_info": null
        }})
    }

    /// A function `Pick(kind : Kind, n : integer) => integer`, with an empty
    /// body.
    fn pick() -> Value {
        json!({"func": {
            "name": "Pick",
            "parameters": [],
            "args": [
                {"name": "kind", "ty": {"named": "Kind"}},
                {"name": "n", "ty": {"int": "un_constrained"}}
            ],
            "body": {"asl": "pass"},
            "return_type": {"int": "un_constrained"},
            "subprogram_type": "function",
            "recurse_limit": null,
            "qualifier": null,
            "override_info": null
        }})
    }

    /// An export declaring `Mem` under two overloads, `Len` once, and `Pick`
    /// over an enumeration `Kind`.
    fn program() -> Program {
        let environment = json!({
            "constants": {},
            "overloads": {"Mem": ["Mem", "Mem-1"], "Len": ["Len"], "Pick": ["Pick"]}
        });
        let kind = json!({"type_decl": ["Kind", {"enum": ["KindA", "KindB"]}]});
        let export = [
            environment,
            func("Mem"),
            func("Mem-1"),
            func("Len"),
            kind,
            pick(),
        ]
        .map(|line| line.to_string())
        .join("\n");
        Program::read(export.as_bytes()).expect("reading the export")
    }

    /// Building the table fails, reporting the expected cause.
    fn assert_rejects(listed: &[(&'static str, Policy)], expected: &str) {
        let err = PolicyTable::from_policies(listed.iter().copied(), &program())
            .expect_err("the table is rejected");
        let reported = format!("{err:#}");
        assert!(reported.contains(expected), "{reported}");
    }

    #[test]
    fn test_rejects_undeclared() {
        assert_rejects(
            &[("Absent", Policy::Boundary)],
            "which declares no subprogram",
        );
    }

    #[test]
    fn test_rejects_renamed_overload() {
        assert_rejects(
            &[("Mem-1", Policy::Boundary)],
            "which is an overload of Mem",
        );
    }

    #[test]
    fn test_rejects_repeated() {
        assert_rejects(
            &[
                ("Len", Policy::Boundary),
                ("Len", Policy::Primitive(Primitive::Len)),
            ],
            "more than once",
        );
    }

    #[test]
    fn test_accepts_split() {
        let table = PolicyTable::from_policies(
            [("Pick", Policy::Split(Split { argument: "kind" }))],
            &program(),
        )
        .expect("the table is accepted");
        assert_eq!(
            table.policy("Pick"),
            Policy::Split(Split { argument: "kind" })
        );
    }

    #[test]
    fn test_rejects_split_overload() {
        assert_rejects(
            &[("Mem", Policy::Split(Split { argument: "kind" }))],
            "split Mem on kind: overloaded",
        );
    }

    #[test]
    fn test_rejects_split_procedure() {
        assert_rejects(
            &[("Len", Policy::Split(Split { argument: "kind" }))],
            "split Len on kind: not a function",
        );
    }

    #[test]
    fn test_rejects_split_unknown_argument() {
        assert_rejects(
            &[("Pick", Policy::Split(Split { argument: "absent" }))],
            "split Pick on absent: no such argument",
        );
    }

    #[test]
    fn test_rejects_split_non_enumeration() {
        assert_rejects(
            &[("Pick", Policy::Split(Split { argument: "n" }))],
            "split Pick on n: not an enumeration",
        );
    }
}
