use std::fmt::{self, Display, Formatter};

use crate::ast::{
    BinOp, Ctx, CtxParam, Decl, DeclEnum, DeclMapping, DeclStruct, Dir, Expr, ExprBinary, Field,
    FieldValue, MappingParam, Program, Stmt, StmtAssign, StmtCall, Type, Value, ValueField,
    ValueStruct,
};

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Type::Bits(n) => write!(f, "bits({n})"),
            Type::Named(name) => write!(f, "{name}"),
        }
    }
}

impl Display for Field {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for DeclStruct {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "struct {} {{", self.name)?;
        for field in &self.fields {
            writeln!(f, "    {field},")?;
        }
        write!(f, "}}")
    }
}

impl Display for DeclEnum {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "enum {} {{", self.name)?;
        for variant in &self.variants {
            writeln!(f, "    {variant},")?;
        }
        write!(f, "}}")
    }
}

impl Display for Decl {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Decl::Struct(s) => write!(f, "{s}"),
            Decl::Enum(e) => write!(f, "{e}"),
            Decl::Mapping(m) => write!(f, "{m}"),
        }
    }
}

impl Display for MappingParam {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for DeclMapping {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "mapping {} ({}) <-> ({})",
            self.name, self.left, self.right
        )?;
        if !self.context.is_empty() {
            writeln!(f)?;
            write!(f, "    context ")?;
            for (i, ctx) in self.context.iter().enumerate() {
                if i > 0 {
                    write!(f, ", ")?;
                }
                write!(f, "{ctx}")?;
            }
            writeln!(f)?;
            writeln!(f, "{{")?;
        } else {
            writeln!(f, " {{")?;
        }
        for stmt in &self.body {
            writeln!(f, "    {stmt}")?;
        }
        write!(f, "}}")
    }
}

impl Display for CtxParam {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let prefix = match self.dir {
            Dir::Bidirectional => "",
            Dir::Forward => "fwd ",
            Dir::Backward => "back ",
        };
        write!(f, "{prefix}({}: {})", self.name, self.ty)
    }
}

impl Display for Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Stmt::Assign(a) => write!(f, "{a}"),
            Stmt::Call(c) => write!(f, "{c}"),
        }
    }
}

impl Display for StmtAssign {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} <-> {};", self.left, self.right)
    }
}

impl Display for StmtCall {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} <-> {}(", self.left, self.func)?;
        for (i, ctx) in self.context.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{ctx}")?;
        }
        write!(f, ") <-> {};", self.right)
    }
}

impl Display for Ctx {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let prefix = match self.dir {
            Dir::Bidirectional => "",
            Dir::Forward => "fwd ",
            Dir::Backward => "back ",
        };
        write!(f, "{prefix}{}: {}", self.name, self.value)
    }
}

impl Display for Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Var(name) => write!(f, "{name}"),
            Expr::Lit(lit) => write!(f, "{lit}"),
            Expr::Variant(enum_name, variant) => write!(f, "{enum_name}::{variant}"),
            Expr::Binary(b) => write!(f, "{b}"),
        }
    }
}

impl Display for BinOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            BinOp::Eq => "==",
            BinOp::Ne => "!=",
            BinOp::Or => "||",
            BinOp::And => "&&",
        };
        write!(f, "{s}")
    }
}

impl Display for ExprBinary {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.left, self.op, self.right)
    }
}

impl Display for Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Value::Var(name) => write!(f, "{name}"),
            Value::Struct(s) => write!(f, "{s}"),
        }
    }
}

impl Display for ValueStruct {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} {{ ", self.name)?;
        for (i, field) in self.fields.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{field}")?;
        }
        write!(f, " }}")
    }
}

impl Display for ValueField {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.value {
            Some(v) => write!(f, "{}: {v}", self.name),
            None => write!(f, "{}", self.name),
        }
    }
}

impl Display for FieldValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            FieldValue::Var(name) => write!(f, "{name}"),
            FieldValue::Default(expr) => write!(f, "default({expr})"),
        }
    }
}

impl Display for Program {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        for (i, decl) in self.decls.iter().enumerate() {
            if i > 0 {
                writeln!(f)?;
            }
            writeln!(f, "{decl}")?;
        }
        Ok(())
    }
}
