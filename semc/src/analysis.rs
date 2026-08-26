//! Deriving facts from a whole semantics program.

use std::collections::BTreeSet;

use crate::ir::{Block, Expr, ExprKind, Name, Semantics, Stmt, Ty};

/// Collects every name read by the block.
///
/// Returns all bound variables that are read in the block. This does not
/// include reads of machine state.
pub fn names_read(block: &Block) -> BTreeSet<&Name> {
    let mut reads = NameCollector::default();
    reads.traverse_block(block);
    reads.names
}

/// The encoding fields the semantics depend on.
///
/// Concretely, this returns the subset of the semantics' parameters that are
/// read in the body.
pub fn params_read(semantics: &Semantics) -> BTreeSet<&Name> {
    let read = names_read(&semantics.body);
    semantics
        .params
        .iter()
        .map(|param| &param.name)
        .filter(|name| read.contains(name))
        .collect()
}

/// Every name the semantics bind, the encoding's free fields included.
pub fn names_bound(semantics: &Semantics) -> BTreeSet<&str> {
    let mut bindings = BindingCollector::default();
    bindings.traverse_semantics(semantics);
    bindings.names
}

/// The named types the semantics name directly.
///
/// A named type reaches emitted code in two places: the enumeration a label
/// belongs to, and the type a parameter is declared at. A binding's type is not
/// one of them, since a binding is emitted without an annotation.
pub fn types_named(semantics: &Semantics) -> BTreeSet<&str> {
    let mut types = TypeCollector::default();
    types.traverse_semantics(semantics);
    types.names
}

/// Reports whether any path through the block writes state.
pub fn writes_state(block: &Block) -> bool {
    block.stmts.iter().any(|stmt| match stmt {
        Stmt::Assign(_) | Stmt::Write(_) => true,
        Stmt::If(conditional) => {
            writes_state(&conditional.then) || writes_state(&conditional.otherwise)
        }
        Stmt::Let(_)
        | Stmt::LetTuple(_)
        | Stmt::Call(_)
        | Stmt::Assert(_)
        | Stmt::Unreachable
        | Stmt::Undefined => false,
    })
}

/// Traversal over semantics IR collecting every name bound.
#[derive(Debug, Default)]
struct BindingCollector<'a> {
    names: BTreeSet<&'a str>,
}

impl<'a> BindingCollector<'a> {
    fn traverse_semantics(&mut self, semantics: &'a Semantics) {
        self.names
            .extend(semantics.params.iter().map(|param| param.name.as_str()));
        self.traverse_block(&semantics.body);
    }

    fn traverse_block(&mut self, block: &'a Block) {
        for stmt in &block.stmts {
            self.traverse_stmt(stmt);
            for inner in stmt.blocks() {
                self.traverse_block(inner);
            }
        }
    }

    fn traverse_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Let(binding) => {
                self.names.insert(&binding.name);
            }
            Stmt::LetTuple(binding) => {
                self.names
                    .extend(binding.binds().map(|field| field.name.as_str()));
            }
            Stmt::If(conditional) => {
                self.names
                    .extend(conditional.binds.iter().map(|bind| bind.name.as_str()));
            }
            Stmt::Call(_)
            | Stmt::Assign(_)
            | Stmt::Write(_)
            | Stmt::Assert(_)
            | Stmt::Unreachable
            | Stmt::Undefined => {}
        }
    }
}

/// Traversal over semantics IR collecting the named types a specification
/// refers to.
#[derive(Debug, Default)]
struct TypeCollector<'a> {
    names: BTreeSet<&'a str>,
}

impl<'a> TypeCollector<'a> {
    fn traverse_semantics(&mut self, semantics: &'a Semantics) {
        for param in &semantics.params {
            self.traverse_ty(&param.ty);
        }
        self.traverse_block(&semantics.body);
    }

    fn traverse_block(&mut self, block: &'a Block) {
        for stmt in &block.stmts {
            for expr in stmt.exprs() {
                self.traverse_expr(expr);
            }
            for inner in stmt.blocks() {
                self.traverse_block(inner);
            }
        }
        for value in block.values().unwrap_or_default() {
            self.traverse_expr(value);
        }
    }

    fn traverse_expr(&mut self, expr: &'a Expr) {
        if let ExprKind::Label(_) = expr.kind {
            self.traverse_ty(&expr.ty);
        }
        for operand in expr.operands() {
            self.traverse_expr(operand);
        }
    }

    fn traverse_ty(&mut self, ty: &'a Ty) {
        if let Some(name) = ty.named() {
            self.names.insert(name);
        }
    }
}

/// Traversal over semantics IR collecting all read names.
#[derive(Debug, Default)]
struct NameCollector<'a> {
    names: BTreeSet<&'a Name>,
}

impl<'a> NameCollector<'a> {
    fn traverse_block(&mut self, block: &'a Block) {
        for stmt in &block.stmts {
            for expr in stmt.exprs() {
                self.traverse_expr(expr);
            }
            for inner in stmt.blocks() {
                self.traverse_block(inner);
            }
        }
        for value in block.values().unwrap_or_default() {
            self.traverse_expr(value);
        }
    }

    fn traverse_expr(&mut self, expr: &'a Expr) {
        if let Some(name) = expr.as_var() {
            self.names.insert(name);
        }
        for operand in expr.operands() {
            self.traverse_expr(operand);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::ir::{Block, Exit, Expr, ExprKind, Field, If, Let, Semantics, Stmt, Ty};

    use super::{names_read, params_read, types_named};

    fn word() -> Expr {
        Expr::var("n", Ty::Bits(64))
    }

    #[test]
    fn test_reads_inside_arm() {
        let arm = Block::plain(vec![Stmt::Assert(word())]);
        let conditional = If::new(Vec::new(), Expr::bool(true), arm, Block::plain(Vec::new()))
            .expect("a conditional binding nothing");
        let body = Block::plain(vec![Stmt::If(conditional)]);
        assert_eq!(names_read(&body), ["n".to_string()].iter().collect());
    }

    #[test]
    fn test_reads_yielded_value() {
        let body = Block {
            stmts: Vec::new(),
            exit: Exit::Yield(vec![word()]),
        };
        assert_eq!(names_read(&body), ["n".to_string()].iter().collect());
    }

    #[test]
    fn test_excludes_bound_type() {
        let label = Expr::new(
            Ty::Named("ShiftType".to_string()),
            ExprKind::Label("ShiftType_LSL".to_string()),
        );
        let binding = Stmt::Let(Let {
            name: "shift".to_string(),
            ty: Ty::Named("ExtendType".to_string()),
            value: label,
        });
        let semantics = Semantics {
            encoding: "ENC".to_string(),
            function: "instr_enc".to_string(),
            params: vec![Field::new("Rd", Ty::Bits(5))],
            body: Block::plain(vec![binding]),
        };
        assert_eq!(types_named(&semantics), ["ShiftType"].into_iter().collect());
    }

    #[test]
    fn test_excludes_unread_param() {
        let semantics = Semantics {
            encoding: "ENC".to_string(),
            function: "instr_enc".to_string(),
            params: vec![Field::new("n", Ty::Bits(64)), Field::new("Rd", Ty::Bits(5))],
            body: Block::plain(vec![Stmt::Assert(word())]),
        };
        assert_eq!(params_read(&semantics), ["n".to_string()].iter().collect());
    }
}
