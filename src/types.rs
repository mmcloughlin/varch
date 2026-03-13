/// Type representation.
#[derive(Debug, Clone)]
pub enum Type {
    Bits(u8),
    Named(String),
}

/// Struct field declaration.
#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub ty: Type,
}

/// Struct type declaration.
#[derive(Debug, Clone)]
pub struct DeclStruct {
    pub name: String,
    pub fields: Vec<Field>,
}

/// Enum type declaration.
#[derive(Debug, Clone)]
pub struct DeclEnum {
    pub name: String,
    pub variants: Vec<String>,
}
