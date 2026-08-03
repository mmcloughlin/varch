use serde::{Deserialize, Serialize};

use crate::source::Ident;

/// Type representation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Type {
    Bits(u8),
    Named(Ident),
    Tuple(Vec<Type>),
}

/// Struct field declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub name: Ident,
    pub ty: Type,
}

/// Struct type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclStruct {
    pub name: Ident,
    pub fields: Vec<Field>,
}

/// Enum type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclEnum {
    pub name: Ident,
    pub variants: Vec<Ident>,
}
