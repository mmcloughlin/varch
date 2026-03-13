/// Type representation.
pub enum Type {
    Bits(u8),
    Named(String),
}

/// Struct field declaration.
pub struct Field {
    pub name: String,
    pub ty: Type,
}

/// Struct type declaration.
pub struct DeclStruct {
    pub name: String,
    pub fields: Vec<Field>,
}

/// Enum type declaration.
pub struct DeclEnum {
    pub name: String,
    pub variants: Vec<String>,
}
