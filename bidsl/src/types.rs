use std::fmt;

use serde::{Deserialize, Serialize};

use crate::source::Ident;

/// Type representation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Type {
    Bits(u8),
    Bounded(Bounded),
    Named(Ident),
    Tuple(Vec<Type>),
}

/// An unsigned integer refined by an inclusive maximum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bounded {
    /// Width of the unsigned integer holding the value: 8 or 16.
    pub backing: u8,
    pub max: Bound,
}

/// The largest value a [`Bounded`] admits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Bound {
    Lit(u16),
    /// Supplied by the call site, for a mapping declared over any bound.
    Var(Ident),
}

impl fmt::Display for Bound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Lit(max) => write!(f, "{max}"),
            Self::Var(name) => write!(f, "{name}"),
        }
    }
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
