use crate::source::Ident;
use crate::{bi, uni};

pub fn linearize(file: &bi::File) -> uni::Program {
    let mut decls = Vec::new();
    for decl in &file.decls {
        match &decl.x {
            bi::DeclKind::Struct(decl_struct) => decls.push(uni::Decl::Struct(decl_struct.clone())),
            bi::DeclKind::Enum(decl_enum) => decls.push(uni::Decl::Enum(decl_enum.clone())),
            bi::DeclKind::Mapping(decl_mapping) => {
                let fns = MappingFunctions::build(decl_mapping);
                decls.push(uni::Decl::Func(fns.forward));
                decls.push(uni::Decl::Func(fns.backward));
            }
        }
    }
    uni::Program { decls }
}

#[derive(Debug)]
pub struct MappingFunctions {
    pub forward: uni::DeclFunc,
    pub backward: uni::DeclFunc,
}

impl MappingFunctions {
    pub fn build(mapping: &bi::DeclMapping) -> Self {
        let forward = Self::build_function(mapping, bi::Dir::Forward);
        let backward = Self::build_function(mapping, bi::Dir::Backward);
        Self { forward, backward }
    }

    fn build_function(mapping: &bi::DeclMapping, dir: bi::Dir) -> uni::DeclFunc {
        // Name.
        let name = Self::directional(&mapping.name, dir);

        // Signature.
        let (input, output) = match dir {
            bi::Dir::Forward => (&mapping.left, &mapping.right),
            bi::Dir::Backward => (&mapping.right, &mapping.left),
        };
        let mut params = vec![uni::FuncParam {
            name: input.name.clone(),
            ty: input.ty.clone(),
        }];
        for ctx in &mapping.context {
            if ctx.dir == Some(dir) {
                params.push(uni::FuncParam {
                    name: ctx.name.clone(),
                    ty: ctx.ty.clone(),
                });
            }
        }

        // Body.
        let mut body: Vec<uni::Stmt> = match dir {
            bi::Dir::Forward => mapping
                .body
                .iter()
                .map(|stmt| Self::build_stmt(stmt, dir))
                .collect(),
            bi::Dir::Backward => mapping
                .body
                .iter()
                .rev()
                .map(|stmt| Self::build_stmt(stmt, dir))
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
        let mut args = vec![Self::build_value(input)];
        for ctx in &stmt_call.context {
            if ctx.dir.is_none() || ctx.dir == Some(dir) {
                args.push(Self::build_expr(&ctx.value));
            }
        }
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
        }
    }

    fn build_pattern_field(field: &bi::ValueField) -> uni::PatternField {
        let pattern = match field.value.as_ref().map(|fv| &fv.x) {
            None => uni::Pattern::Var(field.name.clone()),
            Some(bi::FieldValueKind::Var(var_name)) => uni::Pattern::Var(var_name.clone()),
            Some(bi::FieldValueKind::Variant(v)) => uni::Pattern::Variant(uni::Variant {
                enum_name: v.enum_name.clone(),
                variant: v.variant.clone(),
            }),
            Some(bi::FieldValueKind::Default(_)) => uni::Pattern::Wildcard,
        };
        uni::PatternField {
            name: field.name.clone(),
            pattern,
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
        }
    }

    fn build_value_field(field: &bi::ValueField) -> uni::ExprStructField {
        let value = match field.value.as_ref().map(|fv| &fv.x) {
            None => uni::Expr::Var(field.name.clone()),
            Some(bi::FieldValueKind::Var(var_name)) => uni::Expr::Var(var_name.clone()),
            Some(bi::FieldValueKind::Variant(v)) => uni::Expr::Variant(uni::Variant {
                enum_name: v.enum_name.clone(),
                variant: v.variant.clone(),
            }),
            Some(bi::FieldValueKind::Default(expr)) => Self::build_expr(expr),
        };
        uni::ExprStructField {
            name: field.name.clone(),
            value,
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
