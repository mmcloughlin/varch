use crate::diag::Error;
use crate::source::Ident;
use crate::{bi, uni};

pub fn linearize(file: &bi::File) -> Result<uni::Program, Error> {
    let mut decls = Vec::new();
    for decl in &file.decls {
        match &decl.x {
            bi::DeclKind::Struct(decl_struct) => decls.push(uni::Decl::Struct(decl_struct.clone())),
            bi::DeclKind::Enum(decl_enum) => decls.push(uni::Decl::Enum(decl_enum.clone())),
            bi::DeclKind::Mapping(decl_mapping) => {
                let fns = MappingFunctions::build(decl_mapping)?;
                decls.push(uni::Decl::Func(fns.forward));
                decls.push(uni::Decl::Func(fns.backward));
            }
        }
    }
    Ok(uni::Program { decls })
}

#[derive(Debug)]
pub struct MappingFunctions {
    pub forward: uni::DeclFunc,
    pub backward: uni::DeclFunc,
}

impl MappingFunctions {
    /// The two directions of `mapping`, which has to be written as statements.
    pub fn build(mapping: &bi::DeclMapping) -> Result<Self, Error> {
        let bi::Body::Stmts(stmts) = &mapping.body else {
            return Err(Error::new(
                mapping.name.pos(),
                "nothing lowers a clause body yet",
            ));
        };
        stmts.iter().try_for_each(Self::check_stmt)?;
        Ok(Self {
            forward: Self::build_function(mapping, stmts, bi::Dir::Forward),
            backward: Self::build_function(mapping, stmts, bi::Dir::Backward),
        })
    }

    fn build_function(
        mapping: &bi::DeclMapping,
        stmts: &[bi::Stmt],
        dir: bi::Dir,
    ) -> uni::DeclFunc {
        // Name.
        let name = Self::directional(&mapping.name, dir);

        // Signature.
        let input = mapping.params.on(dir.input());
        let output = mapping.params.on(dir.output());
        let params = vec![uni::FuncParam {
            name: input.name.clone(),
            ty: input.ty.clone(),
        }];

        // Body.
        let mut body: Vec<uni::Stmt> = match dir {
            bi::Dir::Forward => stmts.iter().map(|s| Self::build_stmt(s, dir)).collect(),
            bi::Dir::Backward => stmts
                .iter()
                .rev()
                .map(|s| Self::build_stmt(s, dir))
                .collect(),
        };
        body.push(uni::Stmt::Return(uni::Expr::Var(output.name.clone())));

        uni::DeclFunc {
            name,
            params,
            ret: output.ty.clone(),
            body,
        }
    }

    // A call is a clause form, and `value` is one production shared by both
    // bodies, so a statement body can hold one syntactically. Nothing lowers
    // it.
    fn check_stmt(stmt: &bi::Stmt) -> Result<(), Error> {
        match &stmt.x {
            bi::StmtKind::Assign(a) => {
                Self::check_value(&a.left)?;
                Self::check_value(&a.right)
            }
            bi::StmtKind::Call(c) => {
                Self::check_value(&c.left)?;
                Self::check_value(&c.right)
            }
            bi::StmtKind::Match(m) => m.cases.iter().try_for_each(|c| {
                Self::check_value(&c.left.value)?;
                Self::check_value(&c.right.value)
            }),
        }
    }

    fn check_value(value: &bi::Value) -> Result<(), Error> {
        match &value.x {
            bi::ValueKind::Call(_) => Err(Error::new(
                value.pos,
                "a call may only appear in a clause body",
            )),
            bi::ValueKind::Struct(s) => s
                .fields
                .iter()
                .try_for_each(|f| f.value.as_ref().map_or(Ok(()), Self::check_value)),
            bi::ValueKind::Tuple(elems) => elems.iter().try_for_each(Self::check_value),
            _ => Ok(()),
        }
    }

    fn build_stmt(stmt: &bi::Stmt, dir: bi::Dir) -> uni::Stmt {
        match &stmt.x {
            bi::StmtKind::Assign(bi::StmtAssign { left, right }) => match dir {
                bi::Dir::Forward => Self::build_assign(right, left),
                bi::Dir::Backward => Self::build_assign(left, right),
            },
            bi::StmtKind::Call(stmt_call) => match dir {
                bi::Dir::Forward => {
                    Self::build_call(stmt_call, &stmt_call.left, &stmt_call.right, dir)
                }
                bi::Dir::Backward => {
                    Self::build_call(stmt_call, &stmt_call.right, &stmt_call.left, dir)
                }
            },
            bi::StmtKind::Match(stmt_match) => Self::build_match(stmt_match, dir),
        }
    }

    /// The name of `mapping`'s function in one direction, at the mapping's position.
    fn directional(mapping: &Ident, dir: bi::Dir) -> Ident {
        let suffix = match dir {
            bi::Dir::Forward => "fwd",
            bi::Dir::Backward => "back",
        };
        Ident::new(format!("{mapping}_{suffix}"), mapping.pos())
    }

    fn build_call(
        stmt_call: &bi::StmtCall,
        input: &bi::Value,
        output: &bi::Value,
        dir: bi::Dir,
    ) -> uni::Stmt {
        let func = Self::directional(&stmt_call.func, dir);
        let args = vec![Self::build_value(input)];
        uni::Stmt::Let(uni::StmtLet {
            pattern: Self::build_pattern(output),
            value: uni::Expr::Call(uni::ExprCall { func, args }),
        })
    }

    fn build_assign(left: &bi::Value, right: &bi::Value) -> uni::Stmt {
        uni::Stmt::Let(uni::StmtLet {
            pattern: Self::build_pattern(left),
            value: Self::build_value(right),
        })
    }

    fn build_match(stmt_match: &bi::StmtMatch, dir: bi::Dir) -> uni::Stmt {
        let (scrutinee_val, output_val) = match dir {
            bi::Dir::Forward => (&stmt_match.left, &stmt_match.right),
            bi::Dir::Backward => (&stmt_match.right, &stmt_match.left),
        };
        let cases = stmt_match
            .cases
            .iter()
            .map(|case| Self::build_match_case(case, dir))
            .collect();
        uni::Stmt::Let(uni::StmtLet {
            pattern: Self::build_pattern(output_val),
            value: uni::Expr::Match(Box::new(uni::ExprMatch {
                scrutinee: Self::build_value(scrutinee_val),
                cases,
            })),
        })
    }

    fn build_match_case(case: &bi::MatchCase, dir: bi::Dir) -> uni::MatchCase {
        let (arm, body_arm) = match dir {
            bi::Dir::Forward => (&case.left, &case.right),
            bi::Dir::Backward => (&case.right, &case.left),
        };
        uni::MatchCase {
            pattern: Self::build_pattern(&arm.value),
            guard: arm.guard.as_ref().map(Self::build_expr),
            body: Self::build_value(&body_arm.value),
        }
    }

    fn build_pattern(value: &bi::Value) -> uni::Pattern {
        match &value.x {
            bi::ValueKind::Var(name) => uni::Pattern::Var(name.clone()),
            bi::ValueKind::BitsLit(lit) => uni::Pattern::BitsLit(lit.clone()),
            bi::ValueKind::Variant(v) => uni::Pattern::Variant(uni::Variant {
                enum_name: v.enum_name.clone(),
                variant: v.variant.clone(),
            }),
            bi::ValueKind::Struct(vs) => {
                let fields = vs.fields.iter().map(Self::build_pattern_field).collect();
                uni::Pattern::Struct(uni::PatternStruct {
                    name: vs.name.clone(),
                    fields,
                })
            }
            bi::ValueKind::Tuple(elems) => {
                uni::Pattern::Tuple(elems.iter().map(Self::build_pattern).collect())
            }
            // The direction reading this end ignores what the other one writes
            // here.
            bi::ValueKind::Default(_) => uni::Pattern::Wildcard,
            bi::ValueKind::Call(_) => {
                unreachable!("a statement body with a call is refused in `build`")
            }
        }
    }

    fn build_pattern_field(field: &bi::ValueField) -> uni::PatternField {
        uni::PatternField {
            name: field.name.clone(),
            pattern: Self::build_pattern(&field.to_value()),
        }
    }

    fn build_value(value: &bi::Value) -> uni::Expr {
        match &value.x {
            bi::ValueKind::Var(name) => uni::Expr::Var(name.clone()),
            bi::ValueKind::BitsLit(lit) => uni::Expr::BitsLit(lit.clone()),
            bi::ValueKind::Variant(v) => uni::Expr::Variant(uni::Variant {
                enum_name: v.enum_name.clone(),
                variant: v.variant.clone(),
            }),
            bi::ValueKind::Struct(vs) => {
                let fields = vs.fields.iter().map(Self::build_value_field).collect();
                uni::Expr::Struct(uni::ExprStruct {
                    name: vs.name.clone(),
                    fields,
                })
            }
            bi::ValueKind::Tuple(elems) => {
                uni::Expr::Tuple(elems.iter().map(Self::build_value).collect())
            }
            bi::ValueKind::Default(expr) => Self::build_expr(expr),
            bi::ValueKind::Call(_) => {
                unreachable!("a statement body with a call is refused in `build`")
            }
        }
    }

    fn build_value_field(field: &bi::ValueField) -> uni::ExprStructField {
        uni::ExprStructField {
            name: field.name.clone(),
            value: Self::build_value(&field.to_value()),
        }
    }

    fn build_expr(expr: &bi::Expr) -> uni::Expr {
        match &expr.x {
            bi::ExprKind::Var(name) => uni::Expr::Var(name.clone()),
            bi::ExprKind::BitsLit(lit) => uni::Expr::BitsLit(lit.clone()),
            bi::ExprKind::Variant(v) => uni::Expr::Variant(uni::Variant {
                enum_name: v.enum_name.clone(),
                variant: v.variant.clone(),
            }),
            bi::ExprKind::Binary(b) => uni::Expr::Binary(Box::new(uni::ExprBinary {
                op: match b.op {
                    bi::BinOp::Eq => uni::BinOp::Eq,
                    bi::BinOp::Ne => uni::BinOp::Ne,
                    bi::BinOp::Or => uni::BinOp::Or,
                    bi::BinOp::And => uni::BinOp::And,
                },
                left: Self::build_expr(&b.left),
                right: Self::build_expr(&b.right),
            })),
        }
    }
}
