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
    pub encoding: String,
    pub width: u8,
    pub fixed: Vec<FixedBits>,
    pub fields: Vec<EncodingField>,
    pub ir: IrType,
}

/// A run of bits pinned to a constant value.
///
/// `lsb` is LSB-based; `value` is an MSB-first bit string of
/// length `width`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FixedBits {
    pub lsb: u8,
    pub width: u8,
    pub value: String,
}

/// A named variable field in the encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EncodingField {
    pub name: String,
    pub lsb: u8,
    pub width: u8,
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
