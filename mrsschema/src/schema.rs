//! Intermediate representation of the Rust types to emit.
//!
//! Built from the JSON Schema input by [`crate::build`] and consumed by
//! [`crate::codegen`].

/// A module is the top-level container: a flat list of type definitions,
/// ordered for deterministic output.
#[derive(Debug, Default)]
pub struct Module {
    pub types: Vec<TypeDef>,
}

/// A single named Rust type.
#[derive(Debug)]
pub struct TypeDef {
    pub name: String,
    pub doc: Vec<String>,
    pub kind: TypeKind,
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
    pub doc: Vec<String>,
    pub ty: Ty,
    pub required: bool,
}

/// A tagged-enum variant.
#[derive(Debug)]
pub struct Variant {
    pub name: String,
    pub tag: String,
    pub doc: Vec<String>,
    pub inner: Ty,
}

/// An untagged-enum variant.
#[derive(Debug)]
pub struct UntaggedVariant {
    pub name: String,
    pub doc: Vec<String>,
    pub inner: Ty,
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
