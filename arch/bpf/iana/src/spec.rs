use std::fmt;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use bpf_notation::Stmt;

use crate::schema;

/// Identifier of the sub-registry holding the instruction records.
const INSTRUCTION_SET_ID: &str = "bpf-instruction-set";

/// One instruction registered in the BPF instruction set.
#[derive(Debug, Clone)]
pub struct Instruction {
    pub opcode: u8,
    pub src_reg: Constraint,
    pub offset: Constraint,
    pub imm: Constraint,
    pub description: Description,
    pub groups: Vec<String>,
    pub reference: Reference,
}

/// The defining specification a registration cites.
#[derive(Debug, Clone)]
pub struct Reference {
    /// Identifier of the defining RFC, such as `rfc9669`.
    pub document: String,
    /// Location within the document, as the registry writes it.
    pub location: String,
}

impl TryFrom<&schema::Xref> for Reference {
    type Error = anyhow::Error;

    fn try_from(xref: &schema::Xref) -> Result<Self> {
        if xref.ty != "rfc" {
            bail!("unexpected reference type: {}", xref.ty);
        }
        let location = xref
            .char_data
            .as_ref()
            .context("reference has no location")?;
        Ok(Self {
            document: xref.data.clone(),
            location: location.clone(),
        })
    }
}

/// Constraint on an instruction field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// The registration constrains no value.
    Any,
    /// The registration pins the field to this value.
    Fixed(u32),
}

impl FromStr for Constraint {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s == "any" {
            return Ok(Self::Any);
        }
        Ok(Self::Fixed(parse_integer(s)?))
    }
}

/// An instruction's description.
///
/// RFC 9669 Section 7.2.1 defines it as a "Description of what the
/// instruction does, typically in pseudocode".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    /// A statement in RFC 9669's pseudocode.
    Statement(Stmt),
    /// A note in English, which names no field.
    Note(Note),
}

impl FromStr for Description {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        if let Ok(note) = text.parse() {
            return Ok(Description::Note(note));
        }
        let stmt = text.parse().context("neither a note nor a statement")?;
        Ok(Description::Statement(stmt))
    }
}

impl fmt::Display for Description {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Description::Statement(stmt) => write!(f, "{stmt}"),
            Description::Note(note) => f.write_str(note.text()),
        }
    }
}

/// A note in English the registry writes in place of a statement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Note {
    /// The pseudo instruction carrying a wide instruction's second immediate:
    /// `(additional immediate value)`.
    AdditionalImmediate,
    /// A legacy packet access instruction:
    /// `(deprecated, implementation-specific)`.
    Deprecated,
    /// A helper function call by static ID: `call helper function by static ID`.
    CallHelperByStaticId,
    /// A helper function call by BTF ID: `call helper function by BTF ID`.
    CallHelperByBtfId,
}

impl Note {
    /// The note as the registry writes it.
    pub fn text(self) -> &'static str {
        match self {
            Note::AdditionalImmediate => "(additional immediate value)",
            Note::Deprecated => "(deprecated, implementation-specific)",
            Note::CallHelperByStaticId => "call helper function by static ID",
            Note::CallHelperByBtfId => "call helper function by BTF ID",
        }
    }
}

impl FromStr for Note {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        Ok(match text {
            "(additional immediate value)" => Note::AdditionalImmediate,
            "(deprecated, implementation-specific)" => Note::Deprecated,
            "call helper function by static ID" => Note::CallHelperByStaticId,
            "call helper function by BTF ID" => Note::CallHelperByBtfId,
            _ => bail!("unknown note {text:?}"),
        })
    }
}

impl TryFrom<&schema::Record> for Instruction {
    type Error = anyhow::Error;

    fn try_from(record: &schema::Record) -> Result<Self> {
        // Read the fields an instruction record holds.
        //
        // The IANA BPF Instructions registry contains two sub-registries
        // (conformance groups and instructions) sharing a `<record>` tag.
        // However, they have different child elements, meaning that those in
        // one but not both are `Option<T>` in the `schema::Record` type.
        let opcode = record.opcode.as_ref().context("record has no opcode")?;
        let src_reg = record.src_reg.as_ref().context("record has no src_reg")?;
        let offset = record.offset.as_ref().context("record has no offset")?;
        let imm = record.imm.as_ref().context("record has no imm")?;
        let groups = record.groups.as_ref().context("record has no groups")?;

        // Narrow the opcode to the byte the registration template declares.
        let value = parse_integer(&opcode.char_data).context("opcode")?;
        let opcode =
            u8::try_from(value).with_context(|| format!("opcode out of range: {value:#x}"))?;

        Ok(Self {
            opcode,
            src_reg: src_reg.char_data.parse().context("src_reg")?,
            offset: offset.char_data.parse().context("offset")?,
            imm: imm.char_data.parse().context("imm")?,
            description: record
                .description
                .char_data
                .parse()
                .context("description")?,
            groups: parse_group_names(&groups.char_data),
            reference: (&record.xref).try_into()?,
        })
    }
}

/// The sub-registry holding the instruction records.
pub fn instruction_set(registry: &schema::Registry) -> Result<&schema::Registry> {
    registry
        .registry
        .iter()
        .find(|sub| sub.id == INSTRUCTION_SET_ID)
        .with_context(|| format!("registry has no {INSTRUCTION_SET_ID} sub-registry"))
}

/// Every instruction the registry registers.
pub fn instructions(registry: &schema::Registry) -> Result<Vec<Instruction>> {
    instruction_set(registry)?
        .record
        .iter()
        .map(TryInto::try_into)
        .collect()
}

/// Read the conformance groups a registration lists.
fn parse_group_names(s: &str) -> Vec<String> {
    s.split(',').map(|group| group.trim().to_string()).collect()
}

/// Read an integer field value, in hex or decimal.
fn parse_integer(s: &str) -> Result<u32> {
    let (digits, radix) = match s.strip_prefix("0x") {
        Some(hex) => (hex, 16),
        None => (s, 10),
    };
    u32::from_str_radix(digits, radix).with_context(|| format!("unrecognized field value: {s}"))
}
