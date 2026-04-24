//! Typed representation of the `isaspec` format.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// Top-level container: shared types and a flat list of entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub types: IndexMap<String, SharedType>,
    pub entries: Vec<Entry>,
}

/// A shared IR type used by one or more entries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum SharedType {
    Struct { fields: Vec<Field> },
    Enum { variants: Vec<String> },
}

/// One concrete instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub encoding: Encoding,
    pub ir: IrType,
}

/// Bit-level layout of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encoding {
    pub segments: Vec<Segment>,
}

/// A contiguous slice of an instruction encoding.
///
/// Segments are listed MSB-first.  `lsb` is LSB-based.  `value` is
/// an MSB-first bit string of length `width`, with characters in
/// `{'0', '1', 'x'}`: `0`/`1` pin a bit to a concrete value, `x`
/// leaves it unconstrained.  `name` is set when the regdiagram box
/// names this slice (typically a variable operand field, but a
/// pinned-by-overlay box keeps its name too).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    pub lsb: u8,
    pub width: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub value: String,
}

/// IR type description: a named struct with ordered fields.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IrType {
    pub name: String,
    pub fields: Vec<Field>,
}

/// A named field in a struct-typed entity, shared between [`IrType`]
/// and [`SharedType::Struct`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// A type reference on a field.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldType {
    Named(String),
    Primitive(Primitive),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Primitive {
    Bits { width: u8 },
}
