//! Mappings lowered to unidirectional functions.

use std::collections::HashSet;

use crate::bi::{self, Dir, Directions, Ident, ValueKind};
use crate::derive::{self, Step};
use crate::diag::Error;
use crate::program::Program;
use crate::source::FileId;
use crate::uni;

/// Lower every declaration of the module `id`.
pub fn module(program: &Program, id: FileId) -> Result<uni::Program, Error> {
    let mut decls = Vec::new();
    for decl in &program.module(id).ast.decls {
        match &decl.x {
            bi::DeclKind::Struct(s) => decls.push(uni::Decl::Struct(s.clone())),
            bi::DeclKind::Enum(e) => decls.push(uni::Decl::Enum(e.clone())),
            // An external mapping projects to nothing.
            bi::DeclKind::Mapping(m) if m.is_extern() => {}
            bi::DeclKind::Mapping(m) => {
                let fns = directions(program, m)?;
                decls.push(uni::Decl::Func(fns.forward));
                decls.push(uni::Decl::Func(fns.backward));
            }
        }
    }
    Ok(uni::Program { decls })
}

/// Both directions of `mapping`.
pub fn directions(
    program: &Program,
    mapping: &bi::DeclMapping,
) -> Result<Directions<uni::DeclFunc>, Error> {
    Ok(Directions {
        forward: function(program, mapping, Dir::Forward)?,
        backward: function(program, mapping, Dir::Backward)?,
    })
}

/// `mapping` run in one direction.
fn function(
    program: &Program,
    mapping: &bi::DeclMapping,
    dir: Dir,
) -> Result<uni::DeclFunc, Error> {
    let input = mapping.params.on(dir.input());
    let output = mapping.params.on(dir.output());
    let cases = mapping
        .clauses()
        .iter()
        .map(|clause| case(program, clause, dir))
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
        name: dir.function_name(&mapping.name),
        params: vec![uni::FuncParam {
            name: input.name.clone(),
            ty: input.ty.clone(),
        }],
        ret: output.ty.clone(),
        body,
    })
}

/// One clause as one arm: what the direction reads, and what it then does.
fn case(program: &Program, clause: &bi::Clause, dir: Dir) -> Result<uni::MatchCase, Error> {
    // Derive before lowering, so a call the derivation refuses is reported
    // rather than reaching a value the lowering cannot render.
    let lets = derive::sites(clause)?
        .steps(dir)
        .map(|step| call(program, step, dir))
        .collect();

    Ok(uni::MatchCase {
        pattern: value_pattern(clause.x.on(dir.input())),
        body: uni::Block {
            lets,
            value: value_expr(clause.x.on(dir.output())),
        },
    })
}

/// Where the mapping `name` is defined.
fn callee(program: &Program, name: &Ident) -> uni::Callee {
    match program.decl(name.as_str()) {
        Some(decl) if decl.is_extern() => uni::Callee::Extern,
        _ => uni::Callee::Defined,
    }
}

/// One call, as the binding it becomes.
fn call(program: &Program, step: &Step<'_>, dir: Dir) -> uni::Let {
    // Reading the end the call is written on, the direction already has the
    // field it fills and runs the call to produce the argument. Building that
    // end, it runs the call the other way round.
    let binding = step.binding.clone();
    let (bound, applied) = if step.side == dir.input() {
        (value_pattern(step.arg), uni::Expr::Var(binding))
    } else {
        (uni::Pattern::Var(binding), value_expr(step.arg))
    };

    uni::Let {
        pattern: bound,
        value: uni::Expr::Call(uni::ExprCall {
            mapping: step.mapping.clone(),
            dir,
            callee: callee(program, step.mapping),
            args: vec![applied],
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
                unreachable!("a call outside a struct field is refused in `sites`")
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
        ValueKind::Call(_) => unreachable!("a call outside a struct field is refused in `sites`"),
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
    }
}

fn variant(v: &bi::Variant) -> uni::Variant {
    uni::Variant {
        enum_name: v.enum_name.clone(),
        variant: v.variant.clone(),
    }
}
