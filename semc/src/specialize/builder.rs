//! The semantics under construction.
//!
//! Specialization decides what to build; this decides where a statement goes
//! and what a binding is called. Statements are emitted into the block being
//! built, which nests, and every name bound is remembered so that no two
//! bindings share one.

use std::collections::HashSet;

use anyhow::Result;

use crate::ir::{Expr, Let, Name, Stmt, Ty};
use crate::value::Value;

#[derive(Debug)]
pub(super) struct Builder {
    /// The block being emitted into.
    stmts: Vec<Stmt>,
    /// The blocks it is nested in, outermost first.
    enclosing: Vec<Vec<Stmt>>,
    /// Every name bound so far, so that no name is bound twice.
    bound: HashSet<Name>,
}

impl Builder {
    /// Returns a builder with the semantics' parameter names already bound.
    pub(super) fn new(params: impl IntoIterator<Item = Name>) -> Builder {
        Builder {
            stmts: Vec::new(),
            enclosing: Vec::new(),
            bound: params.into_iter().collect(),
        }
    }

    pub(super) fn emit(&mut self, stmt: Stmt) {
        self.stmts.push(stmt);
    }

    /// Opens a nested block, which later statements are emitted into.
    pub(super) fn open_block(&mut self) {
        let outer = std::mem::take(&mut self.stmts);
        self.enclosing.push(outer);
    }

    /// Closes the open block, returning its statements.
    pub(super) fn close_block(&mut self) -> Vec<Stmt> {
        let outer = self.enclosing.pop().expect("a block was opened");
        std::mem::replace(&mut self.stmts, outer)
    }

    /// Returns a name not already bound.
    ///
    /// Semantics are read beside the pseudocode they came from, so a local
    /// keeps the original source name wherever it can.
    pub(super) fn fresh(&mut self, base: &str) -> Name {
        // Two subprograms may both call something `result`, so the name a
        // second one wants can already be taken.
        let base = identifier(base);
        let mut name = base.clone();
        let mut index = 1;
        while self.bound.contains(&name) {
            name = format!("{base}_{index}");
            index += 1;
        }
        self.bound.insert(name.clone());
        name
    }

    /// Binds a value to a name, and returns a reference to it.
    ///
    /// The type is the one the binding is declared at, which may be wider than
    /// the value's own.
    pub(super) fn bind_value(&mut self, base: &str, ty: Ty, value: Value) -> Result<Value> {
        // A bare name or a literal reads better where it is used than as a
        // copy of itself.
        if !needs_name(&value) {
            return Ok(value);
        }
        let expr = value.into_expr()?;
        let name = self.fresh(base);
        self.emit(Stmt::Let(Let {
            name: name.clone(),
            ty: ty.clone(),
            value: expr,
        }));
        Value::from_expr(Expr::var(name, ty))
    }

    /// Returns the statements built, once every block opened has been closed.
    pub(super) fn finish(self) -> Vec<Stmt> {
        assert!(self.enclosing.is_empty(), "a block is still open");
        self.stmts
    }
}

/// Returns a legal ASL identifier for a base name.
///
/// When the reference desugars a construct it names introduced locals with a
/// leading double underscore. ASL considers double underscore names reserved,
/// so semantics must not produce them.
fn identifier(base: &str) -> Name {
    let name = base
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("_");
    if name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        name
    } else {
        format!("value_{name}")
    }
}

/// Reports whether a value must be bound to a name.
///
/// A literal and a bare variable read as themselves, so a name for one would
/// be a copy of itself. Anything else, a call included, would be repeated at
/// every read of the local that holds it. A tuple is bound element by element and
/// takes no name of its own.
fn needs_name(value: &Value) -> bool {
    match value {
        Value::Int(_) | Value::Bool(_) | Value::Label(_) | Value::Tuple(_) => false,
        Value::Bits(bits) => match bits.segments() {
            [] => false,
            [segment] => segment
                .value()
                .as_expr()
                .is_some_and(|expr| expr.as_var().is_none()),
            _ => true,
        },
        Value::Symbolic(expr) => expr.as_var().is_none(),
    }
}
