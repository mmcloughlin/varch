//! Deriving facts from a whole semantics program.

use std::collections::BTreeSet;

use crate::ir::{Block, Expr, Name, Semantics};

/// Every name the block reads.
///
/// A name the block binds is here only where something reads it. Machine
/// state is read under a name of its own, which is not one of these.
pub fn names_read(block: &Block) -> BTreeSet<&Name> {
    let mut reads = NameCollector::default();
    reads.traverse_block(block);
    reads.names
}

/// The encoding fields the semantics depend on.
///
/// Semantics are closed over their parameters: a field reaching a call they
/// keep is an argument of that call, so it is read where the call stands. A
/// parameter absent here therefore cannot change what the semantics do.
pub fn params_read(semantics: &Semantics) -> BTreeSet<&Name> {
    let read = names_read(&semantics.body);
    semantics
        .params
        .iter()
        .map(|param| &param.name)
        .filter(|name| read.contains(name))
        .collect()
}

/// Gathers the names read, over as much of a program as it is given.
#[derive(Debug, Default)]
struct NameCollector<'a> {
    names: BTreeSet<&'a Name>,
}

impl<'a> NameCollector<'a> {
    /// Traverses a block, and the values it yields.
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

    /// Traverses an expression, and the ones it is built from.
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
    use crate::ir::{Block, Exit, Expr, Field, If, Semantics, Stmt, Ty};

    use super::{names_read, params_read};

    fn word() -> Expr {
        Expr::var("n", Ty::Bits(64))
    }

    /// An arm reads where the block holding the conditional does not.
    #[test]
    fn test_reads_inside_arm() {
        let arm = Block::plain(vec![Stmt::Assert(word())]);
        let conditional = If::new(Vec::new(), Expr::bool(true), arm, Block::plain(Vec::new()))
            .expect("a conditional binding nothing");
        let body = Block::plain(vec![Stmt::If(conditional)]);
        assert_eq!(names_read(&body), ["n".to_string()].iter().collect());
    }

    /// A block reads the values it yields, which no statement holds.
    #[test]
    fn test_reads_yielded_value() {
        let body = Block {
            stmts: Vec::new(),
            exit: Exit::Yield(vec![word()]),
        };
        assert_eq!(names_read(&body), ["n".to_string()].iter().collect());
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
