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
    Mapping(DeclMapping),
}

pub struct MappingParam {
    pub name: String,
    pub ty: String,
}

/// Context parameter declaration for a mapping
pub struct CtxParam {
    pub dir: Dir,
    pub name: String,
    pub ty: String,
}

pub struct DeclMapping {
    pub name: String,
    pub left: MappingParam,
    pub right: MappingParam,
    pub context: Vec<CtxParam>,
    pub body: Vec<Stmt>,
}

pub enum Stmt {
    Assign(StmtAssign),
    Call(StmtCall),
}

pub struct StmtAssign {
    pub left: Value,
    pub right: Value,
}

pub struct StmtCall {
    pub left: Value,
    pub func: String,
    pub context: Vec<Ctx>,
    pub right: Value,
}

pub enum Dir {
    Bidirectional,
    Forward,
    Backward,
}

pub struct Ctx {
    pub dir: Dir,
    pub name: String,
    pub value: Expr,
}

pub enum Expr {
    Var(String),
    Lit(String),
    Variant(String, String), // (enum_name, variant_name)
    Binary(Box<ExprBinary>),
}

pub enum BinOp {
    Eq,
    Ne,
    Or,
    And,
}

pub struct ExprBinary {
    pub op: BinOp,
    pub left: Expr,
    pub right: Expr,
}

pub enum Value {
    Var(String),
    Struct(ValueStruct),
}

pub struct ValueStruct {
    pub name: String,
    pub fields: Vec<ValueField>,
}

pub struct ValueField {
    pub name: String,
    pub value: Option<FieldValue>,
}

pub enum FieldValue {
    /// Variable reference: `field: var_name`
    Var(String),
    /// Default expression: `field: default(expr)`
    Default(Expr),
}

pub struct Program {
    pub decls: Vec<Decl>,
}
