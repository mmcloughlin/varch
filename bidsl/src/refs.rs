//! The modules a module refers to.

use std::collections::BTreeSet;

use crate::diag::Error;
use crate::program::Program;
use crate::source::{FileId, Ident};
use crate::{bi, types};

/// How a bit width renders, which decides whether it names a runtime type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Widths {
    /// The runtime's `bN` and `UNMax`, which the builtins module holds.
    Refined,
    /// A raw unsigned integer, which needs nothing brought into scope.
    Raw,
}

/// The modules the module `id` of `program` refers to, itself excluded.
pub fn referenced_modules(
    program: &Program,
    id: FileId,
    widths: Widths,
) -> Result<BTreeSet<&str>, Error> {
    ReferenceWalk::new(program, widths).run(id)
}

/// A walk over one module's declarations, collecting the modules it refers to.
struct ReferenceWalk<'a> {
    program: &'a Program,
    widths: Widths,
    modules: BTreeSet<&'a str>,
}

impl<'a> ReferenceWalk<'a> {
    fn new(program: &'a Program, widths: Widths) -> Self {
        Self {
            program,
            widths,
            modules: BTreeSet::new(),
        }
    }

    /// The modules the module `id` refers to, itself excluded.
    fn run(mut self, id: FileId) -> Result<BTreeSet<&'a str>, Error> {
        for decl in &self.program.module(id).ast.decls {
            self.decl(&decl.x)?;
        }
        self.modules.remove(self.program.name(id));
        Ok(self.modules)
    }

    /// Record the module declaring `name`.
    fn name(&mut self, name: &Ident) -> Result<(), Error> {
        let Some(module) = self.program.declaring_module(name.as_str()) else {
            return Err(Error::new(
                name.pos(),
                format!("{name} names no declaration"),
            ));
        };
        self.modules.insert(module);
        Ok(())
    }

    /// Record the builtins runtime, which a refined spelling names.
    fn refined(&mut self) {
        if self.widths == Widths::Refined {
            self.modules.insert(bi::BUILTINS_MODULE);
        }
    }

    fn decl(&mut self, decl: &bi::DeclKind) -> Result<(), Error> {
        match decl {
            bi::DeclKind::Struct(s) => s.fields.iter().try_for_each(|f| self.ty(&f.ty)),
            bi::DeclKind::Enum(_) => Ok(()),
            bi::DeclKind::Mapping(m) => self.mapping(m),
        }
    }

    fn mapping(&mut self, m: &bi::DeclMapping) -> Result<(), Error> {
        self.ty(&m.params.left.ty)?;
        self.ty(&m.params.right.ty)?;
        for clause in m.clauses() {
            for arm in [&clause.x.left, &clause.x.right] {
                self.value(&arm.value)?;
                if let Some(guard) = &arm.guard {
                    self.expr(guard)?;
                }
            }
        }
        Ok(())
    }

    fn ty(&mut self, ty: &types::Type) -> Result<(), Error> {
        match ty {
            types::Type::Named(name) => self.name(name),
            types::Type::Bits(_) | types::Type::Bounded(_) => {
                self.refined();
                Ok(())
            }
            types::Type::Tuple(elems) => elems.iter().try_for_each(|e| self.ty(e)),
        }
    }

    fn value(&mut self, value: &bi::Value) -> Result<(), Error> {
        match &value.x {
            bi::ValueKind::Var(_) => Ok(()),
            bi::ValueKind::BitsLit(_) => {
                self.refined();
                Ok(())
            }
            bi::ValueKind::Variant(v) => self.name(&v.enum_name),
            bi::ValueKind::Struct(s) => {
                self.name(&s.name)?;
                s.fields
                    .iter()
                    .filter_map(|f| f.value.as_ref())
                    .try_for_each(|v| self.value(v))
            }
            bi::ValueKind::Tuple(elems) => elems.iter().try_for_each(|e| self.value(e)),
            bi::ValueKind::Default(e) => self.expr(e),
            bi::ValueKind::Call(c) => {
                self.name(&c.mapping)?;
                self.value(&c.arg)
            }
        }
    }

    fn expr(&mut self, expr: &bi::Expr) -> Result<(), Error> {
        match &expr.x {
            bi::ExprKind::Var(_) => Ok(()),
            bi::ExprKind::BitsLit(_) => {
                self.refined();
                Ok(())
            }
            bi::ExprKind::Variant(v) => self.name(&v.enum_name),
            bi::ExprKind::Binary(b) => {
                self.expr(&b.left)?;
                self.expr(&b.right)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The modules `src` refers to, beside a corpus of two other modules.
    fn refs_of(src: &str) -> Result<Vec<String>, Error> {
        let mut program = Program::new();
        program
            .add_text("types", "struct Gpr { index: bits(5) } enum Shift { Lsl }")
            .unwrap();
        program
            .add_text(
                "operands",
                "mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) { Gpr { index: r } <-> r, }",
            )
            .unwrap();
        let id = program.add_text("under_test", src).unwrap();

        Ok(referenced_modules(&program, id, Widths::Refined)?
            .into_iter()
            .map(str::to_string)
            .collect())
    }

    #[test]
    fn test_call_reaches_callee_module() {
        let refs =
            refs_of("mapping m (a: Gpr) <-> (b: Gpr) { Gpr { index: encdec_gpr(a) } <-> b, }")
                .unwrap();

        assert_eq!(refs, ["operands", "types"]);
    }

    #[test]
    fn test_variant_reaches_enum_module() {
        let refs =
            refs_of("mapping m (s: Shift) <-> (t: Shift) { Shift::Lsl <-> Shift::Lsl, }").unwrap();

        assert_eq!(refs, ["types"]);
    }

    #[test]
    fn test_refined_spelling_reaches_builtins() {
        // Reached through a declared width, and through a literal the emitter
        // wraps.
        assert_eq!(refs_of("struct S { f: bits(2) }").unwrap(), ["builtins"]);
        assert_eq!(
            refs_of("mapping m (a: bits(2)) <-> (b: bits(2)) { a <-> 0b01, }").unwrap(),
            ["builtins"],
        );
    }

    #[test]
    fn test_raw_spelling_reaches_nothing() {
        let mut program = Program::new();
        let id = program.add_text("raw", "struct S { f: bits(2) }").unwrap();

        let refs = referenced_modules(&program, id, Widths::Raw).unwrap();

        assert!(refs.is_empty(), "{refs:?}");
    }

    #[test]
    fn test_excludes_self() {
        let refs = refs_of("struct Local { f: Local }").unwrap();

        assert!(refs.is_empty(), "{refs:?}");
    }

    #[test]
    fn test_rejects_undeclared_name() {
        let err = refs_of("struct S { f: Missing }").unwrap_err();

        assert_eq!(err.message, "Missing names no declaration");
    }
}
