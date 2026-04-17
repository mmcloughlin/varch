//! Typed representation of the `isaspec` format.
//!
//! Each [`Entry`] describes one instruction encoding: the bit layout of
//! fixed and variable fields, the IR type used by the generated assembler,
//! and the name of the `bidsl` mapping tying them together. Shared IR types
//! (registers, enums) live on the enclosing [`Module`].

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Top-level container. Holds shared IR types and a flat list of entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Module {
    pub types: IndexMap<String, SharedType>,
    pub entries: Vec<Entry>,
}

/// A shared IR type: a struct (typically a register) or a finite enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum SharedType {
    Struct { fields: Vec<StructField> },
    Enum { variants: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StructField {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// One instruction encoding entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entry {
    /// Encoding identifier, e.g. `"ADD_64_addsub_shift"`. Used as the
    /// basis for mechanical IR-type and mapping naming.
    pub encoding: String,
    /// Instruction encoding width in bits (A64: 32).
    pub width: u8,
    /// Fixed bit runs that distinguish this encoding within its class.
    pub fixed: Vec<FixedBits>,
    /// Variable fields in the encoding. `lsb`/`width` define the bit range.
    pub fields: Vec<EncodingField>,
    /// IR type used by the generated assembler for this encoding.
    pub ir: IrType,
    /// Name of the `bidsl` mapping that encodes/decodes between IR and
    /// encoding-struct representations.
    pub mapping: String,
}

/// A fixed-bit run: `width` bits starting at `lsb`, with the given value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FixedBits {
    pub lsb: u8,
    pub width: u8,
    /// Bit pattern as a binary string of length `width`, MSB first
    /// (e.g. `"10001011"`).
    pub value: String,
}

/// A variable field in the encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EncodingField {
    pub name: String,
    pub lsb: u8,
    pub width: u8,
}

/// IR type description: a struct with named fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrType {
    pub name: String,
    pub fields: Vec<IrField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IrField {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// A Rust-level type reference: either a named shared type or an inline
/// primitive construct (currently only `bits(N)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldType {
    Named(String),
    Complex(ComplexType),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ComplexType {
    Bits { width: u8 },
}
