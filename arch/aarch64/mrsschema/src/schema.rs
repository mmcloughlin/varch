//! Intermediate representation of the Rust types to emit.
//!
//! Built from the JSON Schema input by [`crate::build`] and consumed by
//! [`crate::codegen`].

use std::collections::HashMap;

/// A module is the top-level container: a flat list of type definitions,
/// ordered for deterministic output.
#[derive(Debug, Default)]
pub struct Module {
    pub types: Vec<TypeDef>,
    /// Every schema known to the builder, keyed by its dotted path
    /// (e.g. `"Parameters.Boolean"`).
    pub schemas: HashMap<String, Mapping>,
    /// The schema files' copyright lines, each once, in file order.
    pub copyrights: Vec<String>,
}

/// How a schema corresponds (or not) to a generated type.
#[derive(Debug, Clone)]
pub enum Mapping {
    /// A type was generated for this schema; the string is its name.
    TypeName(String),
    /// The schema is known (present in the source tree) but no type was
    /// generated for it -- typically ARM's "reference schema" files
    /// that exist for documentation grouping.
    NotGenerated,
}

/// A single named Rust type.
#[derive(Debug)]
pub struct TypeDef {
    pub name: String,
    pub kind: TypeKind,
    pub doc: Vec<String>,
}

/// The shape of a type definition.
#[derive(Debug)]
pub enum TypeKind {
    /// A `struct` with named fields.
    Struct { fields: Vec<Field> },
    /// A `#[serde(tag = "...")]` tagged enum.
    TaggedEnum { tag: String, variants: Vec<Variant> },
    /// A `#[serde(untagged)]` enum where each variant is distinguished by
    /// its own shape.
    UntaggedEnum { variants: Vec<UntaggedVariant> },
    /// A type alias or newtype wrapper.
    Newtype { inner: Ty },
}

/// A struct field.
#[derive(Debug)]
pub struct Field {
    pub name: String,
    pub rename: Option<String>,
    pub ty: Ty,
    pub required: bool,
    pub doc: Vec<String>,
}

/// A tagged-enum variant.
#[derive(Debug)]
pub struct Variant {
    pub name: String,
    pub tag: String,
    pub inner: Ty,
    pub doc: Vec<String>,
}

/// An untagged-enum variant.
#[derive(Debug)]
pub struct UntaggedVariant {
    pub name: String,
    pub inner: Ty,
    pub doc: Vec<String>,
}

/// A Rust type expression referenced by a field or variant.
#[derive(Debug, Clone)]
pub enum Ty {
    Bool,
    I64,
    String,
    Json,
    Vec(Box<Ty>),
    Option(Box<Ty>),
    Map(Box<Ty>),
    Named(String),
    Boxed(Box<Ty>),
}
