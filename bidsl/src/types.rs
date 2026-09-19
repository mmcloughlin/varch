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

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Bits(n) => write!(f, "bits({n})"),
            Self::Bounded(b) => write!(f, "{}({})", b.backing, b.max),
            Self::Named(name) => write!(f, "{name}"),
            Self::Tuple(elems) => {
                write!(f, "(")?;
                for (i, elem) in elems.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{elem}")?;
                }
                write!(f, ")")
            }
        }
    }
}

/// An unsigned integer refined by an inclusive maximum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bounded {
    pub backing: Uint,
    pub max: u32,
}

/// A raw unsigned integer backing a refined type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Uint {
    U8,
    U16,
    U32,
}

impl Uint {
    /// The smallest backing that holds `bits`.
    pub fn holding(bits: u8) -> Option<Self> {
        match bits {
            1..=8 => Some(Self::U8),
            9..=16 => Some(Self::U16),
            17..=32 => Some(Self::U32),
            _ => None,
        }
    }

    /// How many bits it holds.
    pub fn bits(self) -> u8 {
        match self {
            Self::U8 => 8,
            Self::U16 => 16,
            Self::U32 => 32,
        }
    }
}

impl fmt::Display for Uint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "u{}", self.bits())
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

impl fmt::Display for DeclStruct {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "struct {} {{", self.name)?;
        for field in &self.fields {
            writeln!(f, "    {}: {},", field.name, field.ty)?;
        }
        write!(f, "}}")
    }
}

/// Enum type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclEnum {
    pub name: Ident,
    pub variants: Vec<Ident>,
}

impl fmt::Display for DeclEnum {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "enum {} {{", self.name)?;
        for variant in &self.variants {
            writeln!(f, "    {variant},")?;
        }
        write!(f, "}}")
    }
}
