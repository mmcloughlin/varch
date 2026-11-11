//! Mappings lowered to unidirectional functions.

use std::collections::HashSet;

use crate::bi::{self, Dir, Directions, Ident, ValueKind};
use crate::derive::{self, Member, Path, Step, StructField};
use crate::diag::{Error, fail};
use crate::program::Program;
use crate::types::Mode;
use crate::uni;

/// Lower every declaration of `file`.
pub fn module(program: &Program, file: &bi::File) -> Result<uni::Program, Error> {
    let mut decls = Vec::new();
    for decl in &file.decls {
        match &decl.x {
            bi::DeclKind::Struct(s) => decls.push(uni::Decl::Struct(s.clone())),
            bi::DeclKind::Enum(e) => decls.push(uni::Decl::Enum(e.clone())),
            // An external declaration projects to nothing.
            bi::DeclKind::ExternType(_) | bi::DeclKind::ExternMapping(_) => {}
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
    let input = &mapping.sig.ends.read_by(dir).param;
    let output = &mapping.sig.ends.built_by(dir).param;
    let param = uni::FuncParam {
        name: input.name.clone(),
        ty: input.ty.clone(),
    };
    let cases = mapping
        .clauses
        .iter()
        .map(|clause| case(program, mapping, clause, dir))
        .collect::<Result<Vec<_>, Error>>()?;

    let matched = uni::Expr::Match(Box::new(uni::ExprMatch {
        scrutinee: param.clone(),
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
        name: dir.function_name(&mapping.sig.name),
        params: vec![param],
        ret: output.ty.clone(),
        body,
    })
}

/// One clause of `mapping` as one arm: what the direction reads, and what it
/// then does.
fn case(
    program: &Program,
    mapping: &bi::DeclMapping,
    clause: &bi::Clause,
    dir: Dir,
) -> Result<uni::MatchCase, Error> {
    // Derive before lowering, so a call the derivation refuses is reported
    // rather than reaching a value the lowering cannot render.
    let lets = derive::sites(program, clause)?
        .steps(dir)
        .map(|step| call(step, dir))
        .collect::<Result<_, Error>>()?;

    let walk = ExprWalk {
        program,
        end: &mapping.sig.ends.built_by(dir).param,
    };
    Ok(uni::MatchCase {
        pattern: value_pattern(clause.x.read_by(dir)),
        body: uni::Block {
            lets,
            value: walk.value(clause.x.built_by(dir), &Path::default())?,
        },
    })
}

/// One call, as the binding it becomes.
fn call(step: &Step<'_>, dir: Dir) -> Result<uni::Let, Error> {
    // In `Struct { x: func(y) }` building takes `y` and binds `x`, and
    // reading takes `x` and binds `y`.
    let binding = step.binding.clone();
    let (bound, applied) = match step.side.mode(dir) {
        Mode::Read => (value_pattern(step.arg), uni::Expr::Var(binding)),
        Mode::Build => (uni::Pattern::Var(binding), arg_expr(step.arg)?),
    };

    Ok(uni::Let {
        pattern: bound,
        value: uni::Expr::Call(uni::ExprCall {
            callee: step.callee.clone(),
            dir: step.callee_dir(dir),
            args: vec![applied],
        }),
    })
}

/// `value` as the pattern the direction reading its end matches.
pub(crate) fn value_pattern(value: &bi::Value) -> uni::Pattern {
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
            ValueKind::Apply(_) => {
                unreachable!("a step outside a struct field is refused in `sites`")
            }
        }
    }

    fn field(&mut self, field: &bi::ValueField) -> uni::PatternField {
        let pattern = match &field.value {
            // A step fills the field, so the field's own name is what the
            // step reads.
            Some(value) if value.x.applies_map() => self.var(&field.name),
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

/// A walk over the end a direction builds, typing each literal by the
/// position it fills.
struct ExprWalk<'a> {
    program: &'a Program,
    /// The parameter the end is a value of.
    end: &'a bi::MappingParam,
}

impl ExprWalk<'_> {
    /// `value`, at `at` in the end, as the expression the direction writes.
    fn value(&self, value: &bi::Value, at: &Path) -> Result<uni::Expr, Error> {
        Ok(match &value.x {
            ValueKind::Var(name) => uni::Expr::Var(name.clone()),
            ValueKind::BitsLit(lit) => self.literal(lit, at)?,
            ValueKind::Variant(v) => uni::Expr::Variant(variant(v)),
            ValueKind::Struct(s) => uni::Expr::Struct(uni::ExprStruct {
                name: s.name.clone(),
                fields: s
                    .fields
                    .iter()
                    .map(|f| self.field(&s.name, f, at))
                    .collect::<Result<_, Error>>()?,
            }),
            ValueKind::Tuple(elems) => uni::Expr::Tuple(
                elems
                    .iter()
                    .enumerate()
                    .map(|(index, e)| self.value(e, &at.join(Member::Index(index))))
                    .collect::<Result<_, Error>>()?,
            ),
            ValueKind::Default(e) => match &e.x {
                bi::ExprKind::Var(name) => uni::Expr::Var(name.clone()),
                bi::ExprKind::BitsLit(lit) => self.literal(lit, at)?,
                bi::ExprKind::Variant(v) => uni::Expr::Variant(variant(v)),
            },
            // The step ran before this, binding the field it fills.
            ValueKind::Apply(_) => {
                unreachable!("a step outside a struct field is refused in `sites`")
            }
        })
    }

    /// The field `field` of a `struct_name` at `at`.
    fn field(
        &self,
        struct_name: &Ident,
        field: &bi::ValueField,
        at: &Path,
    ) -> Result<uni::ExprStructField, Error> {
        let value = match &field.value {
            // The step bound the field's own name.
            Some(value) if value.x.applies_map() => uni::Expr::Var(field.name.clone()),
            Some(value) => {
                let member = Member::Named(StructField {
                    struct_name: struct_name.clone(),
                    field: field.name.clone(),
                });
                self.value(value, &at.join(member))?
            }
            None => uni::Expr::Var(field.name.clone()),
        };
        Ok(uni::ExprStructField {
            name: field.name.clone(),
            value,
        })
    }

    /// The literal `lit` at `at`, of its position's type.
    fn literal(&self, lit: &bi::BitsLit, at: &Path) -> Result<uni::Expr, Error> {
        Ok(uni::Expr::BitsLit(uni::Literal {
            lit: lit.clone(),
            ty: at.ty_in(self.program, self.end)?.clone(),
        }))
    }
}

/// A call's argument as an expression.
///
/// An argument is built from names alone.
pub(crate) fn arg_expr(arg: &bi::Value) -> Result<uni::Expr, Error> {
    Ok(match &arg.x {
        ValueKind::Var(name) => uni::Expr::Var(name.clone()),
        ValueKind::Struct(s) => uni::Expr::Struct(uni::ExprStruct {
            name: s.name.clone(),
            fields: s
                .fields
                .iter()
                .map(|f| {
                    Ok(uni::ExprStructField {
                        name: f.name.clone(),
                        value: arg_expr(&f.to_value())?,
                    })
                })
                .collect::<Result<_, Error>>()?,
        }),
        ValueKind::Tuple(elems) => {
            uni::Expr::Tuple(elems.iter().map(arg_expr).collect::<Result<_, Error>>()?)
        }
        ValueKind::BitsLit(_)
        | ValueKind::Variant(_)
        | ValueKind::Default(_)
        | ValueKind::Apply(_) => {
            fail!(arg.pos, "a call's argument is built from names alone")
        }
    })
}

fn variant(v: &bi::Variant) -> uni::Variant {
    uni::Variant {
        enum_name: v.enum_name.clone(),
        variant: v.variant.clone(),
    }
}
