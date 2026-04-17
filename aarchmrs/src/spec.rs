//! Convenience spec view over the raw [`crate::instructions`] types.
//!
//! Load a [`Spec`] from `Instructions.json`, then use [`Spec::find_encoding`]
//! to locate a leaf instruction by encoding name and walk its enclosing
//! definitions.

use std::path::Path;

use anyhow::{Context, Result};

use crate::instructions::{
    InstructionEncodesetEncodeset, InstructionInstruction, InstructionInstructionChildrenItem,
    InstructionInstructionGroup, InstructionInstructionGroupChildrenItem,
    InstructionInstructionSet, InstructionInstructionSetChildrenItem, InstructionInstructions,
};

/// Top-level AARCHMRS instructions loaded from `Instructions.json`.
pub struct Spec {
    pub instructions: InstructionInstructions,
}

impl Spec {
    /// Load and parse `Instructions.json` from the given path.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("read {}", path.display()))?;
        let instructions = serde_json::from_str(&text).context("parse Instructions.json")?;
        Ok(Self { instructions })
    }

    /// Find a leaf [`InstructionInstruction`] by its encoding `name` and
    /// return a view that includes its ancestors (InstructionSet plus any
    /// enclosing InstructionGroups).
    pub fn find_encoding(&self, name: &str) -> Option<Encoding<'_>> {
        let sets = self.instructions.instructions.as_ref()?;
        for set in sets {
            if let Some(encoding) = find_in_set(set, name) {
                return Some(encoding);
            }
        }
        None
    }
}

/// A leaf encoding together with the path of enclosing definitions that
/// contribute to its full encoding.
pub struct Encoding<'a> {
    pub instruction: &'a InstructionInstruction,
    /// Root-to-leaf: InstructionSet first, then any nested InstructionGroups.
    pub ancestors: Vec<Ancestor<'a>>,
}

impl<'a> Encoding<'a> {
    /// Instruction encoding name.
    pub fn name(&self) -> &'a str {
        &self.instruction.name.0
    }

    /// All encodesets that contribute to this encoding, in root-to-leaf
    /// order. The leaf's own encodeset comes last.
    pub fn encodesets(&self) -> impl Iterator<Item = &'a InstructionEncodesetEncodeset> + '_ {
        self.ancestors
            .iter()
            .map(Ancestor::encoding)
            .chain(std::iter::once(&self.instruction.encoding))
    }
}

/// An enclosing definition that contributes an encodeset to a leaf
/// instruction.
#[derive(Clone)]
pub enum Ancestor<'a> {
    Set(&'a InstructionInstructionSet),
    Group(&'a InstructionInstructionGroup),
}

impl<'a> Ancestor<'a> {
    pub fn encoding(&self) -> &'a InstructionEncodesetEncodeset {
        match self {
            Self::Set(s) => &s.encoding,
            Self::Group(g) => &g.encoding,
        }
    }
}

fn find_in_set<'a>(set: &'a InstructionInstructionSet, name: &str) -> Option<Encoding<'a>> {
    let ancestors = vec![Ancestor::Set(set)];
    let children = set.children.as_ref()?;
    for child in children {
        match child {
            InstructionInstructionSetChildrenItem::InstructionInstruction(inst) => {
                if let Some(enc) = find_in_instruction(inst, name, &ancestors) {
                    return Some(enc);
                }
            }
            InstructionInstructionSetChildrenItem::InstructionInstructionGroup(group) => {
                if let Some(enc) = find_in_group(group, name, &ancestors) {
                    return Some(enc);
                }
            }
        }
    }
    None
}

fn find_in_group<'a>(
    group: &'a InstructionInstructionGroup,
    name: &str,
    parents: &[Ancestor<'a>],
) -> Option<Encoding<'a>> {
    let mut ancestors = parents.to_vec();
    ancestors.push(Ancestor::Group(group));
    let children = group.children.as_ref()?;
    for child in children {
        match child {
            InstructionInstructionGroupChildrenItem::InstructionInstruction(inst) => {
                if let Some(enc) = find_in_instruction(inst, name, &ancestors) {
                    return Some(enc);
                }
            }
            InstructionInstructionGroupChildrenItem::InstructionInstructionGroup(sub) => {
                if let Some(enc) = find_in_group(sub, name, &ancestors) {
                    return Some(enc);
                }
            }
        }
    }
    None
}

fn find_in_instruction<'a>(
    inst: &'a InstructionInstruction,
    name: &str,
    ancestors: &[Ancestor<'a>],
) -> Option<Encoding<'a>> {
    if inst.name.0 == name {
        return Some(Encoding {
            instruction: inst,
            ancestors: ancestors.to_vec(),
        });
    }
    let children = inst.children.as_ref()?;
    for child in children {
        if let InstructionInstructionChildrenItem::InstructionInstruction(sub) = child
            && let Some(enc) = find_in_instruction(sub, name, ancestors)
        {
            return Some(enc);
        }
    }
    None
}
