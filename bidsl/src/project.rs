//! Mappings lowered to unidirectional functions.

use std::collections::HashSet;

use crate::bi::{self, Dir, Directions, Ident, ValueKind};
use crate::derive::{self, Step};
use crate::diag::Error;
use crate::{linearize, uni};

/// Lower every declaration of `file`.
pub fn program(file: &bi::File) -> Result<uni::Program, Error> {
    let mut decls = Vec::new();
    for decl in &file.decls {
        match &decl.x {
            bi::DeclKind::Struct(s) => decls.push(uni::Decl::Struct(s.clone())),
            bi::DeclKind::Enum(e) => decls.push(uni::Decl::Enum(e.clone())),
            bi::DeclKind::Mapping(m) => {
                let fns = directions(m)?;
                decls.push(uni::Decl::Func(fns.forward));
                decls.push(uni::Decl::Func(fns.backward));
            }
        }
    }
    Ok(uni::Program { decls })
}

/// Both directions of `mapping`, whichever body form it is written in.
pub fn directions(mapping: &bi::DeclMapping) -> Result<Directions<uni::DeclFunc>, Error> {
    let bi::Body::Clauses(clauses) = &mapping.body else {
        // Transitional: the statement path lowers its own bodies, and goes
        // when the corpus is on clauses.
        let fns = linearize::MappingFunctions::build(mapping)?;
        return Ok(Directions {
            forward: fns.forward,
            backward: fns.backward,
        });
    };
    Ok(Directions {
        forward: function(mapping, clauses, Dir::Forward)?,
        backward: function(mapping, clauses, Dir::Backward)?,
    })
}

/// The name of `mapping`'s function in one direction, at the mapping's position.
pub fn directional(mapping: &Ident, dir: Dir) -> Ident {
    Ident::new(format!("{mapping}_{}", dir.abbrev()), mapping.pos())
}

/// `mapping` run in one direction.
fn function(
    mapping: &bi::DeclMapping,
    clauses: &[bi::Clause],
    dir: Dir,
) -> Result<uni::DeclFunc, Error> {
    let input = mapping.params.on(dir.input());
    let output = mapping.params.on(dir.output());
    let cases = clauses
        .iter()
        .map(|clause| case(clause, dir))
        .collect::<Result<Vec<_>, Error>>()?;

    let matched = uni::Expr::Match(Box::new(uni::ExprMatch {
        scrutinee: uni::Expr::Var(input.name.clone()),
        cases,
    }));
    let body = uni::Block {
        lets: vec![uni::Let {
            pattern: uni::Pattern::Var(output.name.clone()),
            value: matched,
        }],
        value: uni::Expr::Var(output.name.clone()),
    };

    Ok(uni::DeclFunc {
        name: directional(&mapping.name, dir),
        params: vec![uni::FuncParam {
            name: input.name.clone(),
            ty: input.ty.clone(),
        }],
        ret: output.ty.clone(),
        body,
    })
}

/// One clause as one arm: what the direction reads, and what it then does.
fn case(clause: &bi::Clause, dir: Dir) -> Result<uni::MatchCase, Error> {
    let read = clause.x.on(dir.input());

    // Derive before lowering, so a call the derivation refuses is reported
    // rather than reaching a value the lowering cannot render.
    let lets = derive::steps(clause, dir)?
        .iter()
        .map(|step| call(step, dir))
        .collect();

    Ok(uni::MatchCase {
        pattern: value_pattern(&read.value),
        guard: read.guard.as_ref().map(expr),
        body: uni::Block {
            lets,
            value: value_expr(&clause.x.on(dir.output()).value),
        },
    })
}

/// One call, as the binding it becomes.
fn call(step: &Step<'_>, dir: Dir) -> uni::Let {
    uni::Let {
        pattern: value_pattern(step.output(dir)),
        value: uni::Expr::Call(uni::ExprCall {
            func: directional(step.mapping, dir),
            args: vec![value_expr(step.input(dir))],
        }),
    }
}

/// `value` as the pattern the direction reading its end matches.
fn value_pattern(value: &bi::Value) -> uni::Pattern {
    PatternWalk::default().pattern(value)
}

/// The names a pattern has bound, so that a repeat does not bind twice.
#[derive(Default)]
struct PatternWalk {
    bound: HashSet<Ident>,
}

impl PatternWalk {
    fn pattern(&mut self, value: &bi::Value) -> uni::Pattern {
        match &value.x {
            ValueKind::Var(name) => self.var(name),
            ValueKind::BitsLit(lit) => uni::Pattern::BitsLit(lit.clone()),
            ValueKind::Variant(v) => uni::Pattern::Variant(variant(v)),
            ValueKind::Struct(s) => uni::Pattern::Struct(uni::PatternStruct {
                name: s.name.clone(),
                fields: s.fields.iter().map(|f| self.field(f)).collect(),
            }),
            ValueKind::Tuple(elems) => {
                uni::Pattern::Tuple(elems.iter().map(|e| self.pattern(e)).collect())
            }
            // The direction reading this end ignores what the other one writes
            // here.
            ValueKind::Default(_) => uni::Pattern::Wildcard,
            ValueKind::Call(_) => {
                unreachable!("a call outside a struct field is refused in `steps`")
            }
        }
    }

    fn field(&mut self, field: &bi::ValueField) -> uni::PatternField {
        let pattern = match &field.value {
            // A call fills the field, so the field's own name is what the
            // call reads.
            Some(value) if matches!(value.x, ValueKind::Call(_)) => self.var(&field.name),
            Some(value) => self.pattern(value),
            None => self.var(&field.name),
        };
        uni::PatternField {
            name: field.name.clone(),
            pattern,
        }
    }

    /// `name` bound, or a wildcard where this pattern already binds it.
    fn var(&mut self, name: &Ident) -> uni::Pattern {
        if self.bound.insert(name.clone()) {
            uni::Pattern::Var(name.clone())
        } else {
            uni::Pattern::Wildcard
        }
    }
}

/// `value` as the expression the direction building its end writes.
fn value_expr(value: &bi::Value) -> uni::Expr {
    match &value.x {
        ValueKind::Var(name) => uni::Expr::Var(name.clone()),
        ValueKind::BitsLit(lit) => uni::Expr::BitsLit(lit.clone()),
        ValueKind::Variant(v) => uni::Expr::Variant(variant(v)),
        ValueKind::Struct(s) => uni::Expr::Struct(uni::ExprStruct {
            name: s.name.clone(),
            fields: s.fields.iter().map(value_expr_field).collect(),
        }),
        ValueKind::Tuple(elems) => uni::Expr::Tuple(elems.iter().map(value_expr).collect()),
        ValueKind::Default(e) => expr(e),
        // The call ran before this, binding the field it fills.
        ValueKind::Call(_) => unreachable!("a call outside a struct field is refused in `steps`"),
    }
}

fn value_expr_field(field: &bi::ValueField) -> uni::ExprStructField {
    let value = match &field.value {
        // The call bound the field's own name.
        Some(value) if matches!(value.x, ValueKind::Call(_)) => uni::Expr::Var(field.name.clone()),
        Some(value) => value_expr(value),
        None => uni::Expr::Var(field.name.clone()),
    };
    uni::ExprStructField {
        name: field.name.clone(),
        value,
    }
}

fn expr(e: &bi::Expr) -> uni::Expr {
    match &e.x {
        bi::ExprKind::Var(name) => uni::Expr::Var(name.clone()),
        bi::ExprKind::BitsLit(lit) => uni::Expr::BitsLit(lit.clone()),
        bi::ExprKind::Variant(v) => uni::Expr::Variant(variant(v)),
        bi::ExprKind::Binary(b) => uni::Expr::Binary(Box::new(uni::ExprBinary {
            op: match b.op {
                bi::BinOp::Eq => uni::BinOp::Eq,
                bi::BinOp::Ne => uni::BinOp::Ne,
                bi::BinOp::Or => uni::BinOp::Or,
                bi::BinOp::And => uni::BinOp::And,
            },
            left: expr(&b.left),
            right: expr(&b.right),
        })),
    }
}

fn variant(v: &bi::Variant) -> uni::Variant {
    uni::Variant {
        enum_name: v.enum_name.clone(),
        variant: v.variant.clone(),
    }
}
