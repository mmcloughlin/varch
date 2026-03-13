use std::fmt::{self, Display, Formatter};

use crate::bi;
use crate::uni;

// Shared types

impl Display for bi::Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::Type::Bits(n) => write!(f, "bits({n})"),
            bi::Type::Named(name) => write!(f, "{name}"),
        }
    }
}

impl Display for bi::Field {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for bi::DeclStruct {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "struct {} {{", self.name)?;
        for field in &self.fields {
            writeln!(f, "    {field},")?;
        }
        write!(f, "}}")
    }
}

impl Display for bi::DeclEnum {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "enum {} {{", self.name)?;
        for variant in &self.variants {
            writeln!(f, "    {variant},")?;
        }
        write!(f, "}}")
    }
}

// Bidirectional AST

impl Display for bi::Decl {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::Decl::Struct(s) => write!(f, "{s}"),
            bi::Decl::Enum(e) => write!(f, "{e}"),
            bi::Decl::Mapping(m) => write!(f, "{m}"),
        }
    }
}

impl Display for bi::MappingParam {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for bi::DeclMapping {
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

impl Display for bi::CtxParam {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let prefix = match self.dir {
            None => "",
            Some(bi::Dir::Forward) => "fwd ",
            Some(bi::Dir::Backward) => "back ",
        };
        write!(f, "{prefix}({}: {})", self.name, self.ty)
    }
}

impl Display for bi::Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::Stmt::Assign(a) => write!(f, "{a}"),
            bi::Stmt::Call(c) => write!(f, "{c}"),
            bi::Stmt::Match(m) => write!(f, "{m}"),
        }
    }
}

impl Display for bi::StmtMatch {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "match {} <-> {} {{", self.left, self.right)?;
        for case in &self.cases {
            writeln!(f, "        {case},")?;
        }
        write!(f, "    }}")
    }
}

impl Display for bi::MatchCase {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} <-> {}", self.left, self.right)
    }
}

impl Display for bi::MatchArm {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.value)?;
        if let Some(guard) = &self.guard {
            write!(f, " if {guard}")?;
        }
        Ok(())
    }
}

impl Display for bi::StmtAssign {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} <-> {};", self.left, self.right)
    }
}

impl Display for bi::StmtCall {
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

impl Display for bi::Ctx {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let prefix = match self.dir {
            None => "",
            Some(bi::Dir::Forward) => "fwd ",
            Some(bi::Dir::Backward) => "back ",
        };
        write!(f, "{prefix}{}: {}", self.name, self.value)
    }
}

impl Display for bi::Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::Expr::Var(name) => write!(f, "{name}"),
            bi::Expr::Lit(lit) => write!(f, "{lit}"),
            bi::Expr::Variant(enum_name, variant) => write!(f, "{enum_name}::{variant}"),
            bi::Expr::Binary(b) => write!(f, "{b}"),
        }
    }
}

impl Display for bi::BinOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            bi::BinOp::Eq => "==",
            bi::BinOp::Ne => "!=",
            bi::BinOp::Or => "||",
            bi::BinOp::And => "&&",
        };
        write!(f, "{s}")
    }
}

impl Display for bi::ExprBinary {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.left, self.op, self.right)
    }
}

impl Display for bi::Value {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::Value::Var(name) => write!(f, "{name}"),
            bi::Value::Lit(lit) => write!(f, "{lit}"),
            bi::Value::Struct(s) => write!(f, "{s}"),
        }
    }
}

impl Display for bi::ValueStruct {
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

impl Display for bi::ValueField {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.value {
            Some(v) => write!(f, "{}: {v}", self.name),
            None => write!(f, "{}", self.name),
        }
    }
}

impl Display for bi::FieldValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            bi::FieldValue::Var(name) => write!(f, "{name}"),
            bi::FieldValue::Variant(enum_name, variant) => write!(f, "{enum_name}::{variant}"),
            bi::FieldValue::Default(expr) => write!(f, "default({expr})"),
        }
    }
}

impl Display for bi::Program {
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

// Unidirectional AST

impl Display for uni::Program {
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

impl Display for uni::Decl {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            uni::Decl::Struct(s) => write!(f, "{s}"),
            uni::Decl::Enum(e) => write!(f, "{e}"),
            uni::Decl::Func(func) => write!(f, "{func}"),
        }
    }
}

impl Display for uni::DeclFunc {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "fn {}(", self.name)?;
        for (i, param) in self.params.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{param}")?;
        }
        writeln!(f, ") -> {} {{", self.ret)?;
        for stmt in &self.body {
            writeln!(f, "    {stmt}")?;
        }
        write!(f, "}}")
    }
}

impl Display for uni::FuncParam {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.ty)
    }
}

impl Display for uni::Stmt {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            uni::Stmt::Let(s) => write!(f, "{s}"),
            uni::Stmt::Return(e) => write!(f, "return {e};"),
        }
    }
}

impl Display for uni::StmtLet {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "let {} = {};", self.pattern, self.value)
    }
}

impl Display for uni::Pattern {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            uni::Pattern::Wildcard => write!(f, "_"),
            uni::Pattern::Var(name) => write!(f, "{name}"),
            uni::Pattern::Lit(lit) => write!(f, "{lit}"),
            uni::Pattern::Variant(enum_name, variant) => write!(f, "{enum_name}::{variant}"),
            uni::Pattern::Struct(s) => write!(f, "{s}"),
        }
    }
}

impl Display for uni::PatternStruct {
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

impl Display for uni::PatternField {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.pattern)
    }
}

impl Display for uni::Expr {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            uni::Expr::Var(name) => write!(f, "{name}"),
            uni::Expr::Lit(lit) => write!(f, "{lit}"),
            uni::Expr::Variant(enum_name, variant) => write!(f, "{enum_name}::{variant}"),
            uni::Expr::Call(c) => write!(f, "{c}"),
            uni::Expr::Struct(s) => write!(f, "{s}"),
            uni::Expr::Field(expr, name) => write!(f, "{expr}.{name}"),
            uni::Expr::Binary(b) => write!(f, "{b}"),
            uni::Expr::Match(m) => write!(f, "{m}"),
        }
    }
}

impl Display for uni::ExprMatch {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        writeln!(f, "match {} {{", self.scrutinee)?;
        for case in &self.cases {
            writeln!(f, "        {case},")?;
        }
        write!(f, "    }}")
    }
}

impl Display for uni::MatchCase {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.pattern)?;
        if let Some(guard) = &self.guard {
            write!(f, " if {guard}")?;
        }
        write!(f, " => {}", self.body)
    }
}

impl Display for uni::ExprCall {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}(", self.func)?;
        for (i, arg) in self.args.iter().enumerate() {
            if i > 0 {
                write!(f, ", ")?;
            }
            write!(f, "{arg}")?;
        }
        write!(f, ")")
    }
}

impl Display for uni::ExprStruct {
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

impl Display for uni::ExprField {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.name, self.value)
    }
}

impl Display for uni::BinOp {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            uni::BinOp::Eq => "==",
            uni::BinOp::Ne => "!=",
            uni::BinOp::Or => "||",
            uni::BinOp::And => "&&",
        };
        write!(f, "{s}")
    }
}

impl Display for uni::ExprBinary {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{} {} {}", self.left, self.op, self.right)
    }
}
