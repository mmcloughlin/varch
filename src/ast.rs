pub enum Type {
    Bits(u8),
    Named(String),
}

pub struct Field {
    pub name: String,
    pub ty: Type,
}

pub struct DeclStruct {
    pub name: String,
    pub fields: Vec<Field>,
}

pub struct DeclEnum {
    pub name: String,
    pub variants: Vec<String>,
}

pub enum Decl {
    Struct(DeclStruct),
    Enum(DeclEnum),
}

pub struct Program {
    pub decls: Vec<Decl>,
}
