use serde::{Deserialize, Serialize};

/// Type representation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum Type {
    Bits(u8),
    Named(String),
    Tuple(Vec<Type>),
}

/// Struct field declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Field {
    pub name: String,
    pub ty: Type,
}

/// Struct type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclStruct {
    pub name: String,
    pub fields: Vec<Field>,
}

/// Enum type declaration.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeclEnum {
    pub name: String,
    pub variants: Vec<String>,
}
