//! The modules a module refers to.

use std::collections::BTreeSet;
use std::fmt;

use crate::diag::{Error, fail};
use crate::program::Program;
use crate::source::{FileId, Ident};
use crate::{bi, types};

/// The modules the module `id` of `program` refers to, itself excluded.
pub fn referenced_modules(program: &Program, id: FileId) -> Result<BTreeSet<&str>, Error> {
    ReferenceWalk::new(program).run(id)
}

/// The kind of declaration a name refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Struct,
    Enum,
    ExternType,
    Mapping,
}

impl Kind {
    /// The kind `decl` declares.
    ///
    /// A mapping is one kind, whether bidsl defines it or not.
    fn of(decl: &bi::DeclKind) -> Self {
        match decl {
            bi::DeclKind::Struct(_) => Self::Struct,
            bi::DeclKind::Enum(_) => Self::Enum,
            bi::DeclKind::ExternType(_) => Self::ExternType,
            bi::DeclKind::Mapping(_) | bi::DeclKind::ExternMapping(_) => Self::Mapping,
        }
    }
}

/// The kind as a phrase for a diagnostic: `a struct`.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Struct => "a struct",
            Self::Enum => "an enum",
            Self::ExternType => "an extern type",
            Self::Mapping => "a mapping",
        })
    }
}

/// A walk over one module's declarations, collecting the modules it refers to.
struct ReferenceWalk<'a> {
    program: &'a Program,
    modules: BTreeSet<&'a str>,
}

impl<'a> ReferenceWalk<'a> {
    fn new(program: &'a Program) -> Self {
        Self {
            program,
            modules: BTreeSet::new(),
        }
    }

    /// The modules the module `id` refers to, itself excluded.
    fn run(mut self, id: FileId) -> Result<BTreeSet<&'a str>, Error> {
        for decl in &self.program.module(id).decls {
            self.decl(&decl.x)?;
        }
        self.modules.remove(self.program.name(id));
        Ok(self.modules)
    }

    /// Record the module declaring `name`, which has to be a `kind`.
    fn name(&mut self, name: &Ident, kind: Kind) -> Result<(), Error> {
        let found = Kind::of(self.resolve(name)?);
        if found != kind {
            fail!(name.pos(), "{name} names {found}, where {kind} is expected");
        }
        Ok(())
    }

    /// Record the module declaring `name`, which has to be a type.
    fn type_name(&mut self, name: &Ident) -> Result<(), Error> {
        let decl = self.resolve(name)?;
        if !decl.is_type() {
            let found = Kind::of(decl);
            fail!(name.pos(), "{name} names {found}, where a type is expected");
        }
        Ok(())
    }

    /// The declaration `name` binds, recording the module declaring it.
    fn resolve(&mut self, name: &Ident) -> Result<&'a bi::DeclKind, Error> {
        let (Some(module), Some(decl)) = (
            self.program.declaring_module(name.as_str()),
            self.program.decl(name.as_str()),
        ) else {
            fail!(name.pos(), "{name} names no declaration");
        };
        self.modules.insert(module);
        Ok(decl)
    }

    /// Record the module declaring the mapping `name`.
    ///
    /// For a mapping defined outside bidsl, also record the modules its ends
    /// reach. The module asserts the mapping is a bijection between those ends,
    /// so it has to import them.
    fn callee(&mut self, name: &Ident) -> Result<(), Error> {
        self.name(name, Kind::Mapping)?;
        if let Some(bi::DeclKind::ExternMapping(sig)) = self.program.decl(name.as_str()) {
            self.signature(sig)?;
        }
        Ok(())
    }

    /// Record `prim`, which a refined spelling names.
    fn refined(&mut self) {
        self.modules.insert(bi::PRIM_MODULE);
    }

    fn decl(&mut self, decl: &bi::DeclKind) -> Result<(), Error> {
        match decl {
            bi::DeclKind::Struct(s) => s.fields.iter().try_for_each(|f| self.ty(&f.ty)),
            bi::DeclKind::Enum(_) | bi::DeclKind::ExternType(_) => Ok(()),
            bi::DeclKind::Mapping(m) => self.mapping(m),
            bi::DeclKind::ExternMapping(sig) => self.signature(sig),
        }
    }

    fn mapping(&mut self, m: &bi::DeclMapping) -> Result<(), Error> {
        self.signature(&m.sig)?;
        for clause in &m.clauses {
            self.value(&clause.x.left)?;
            self.value(&clause.x.right)?;
        }
        Ok(())
    }

    /// Record the modules a mapping's ends reach.
    fn signature(&mut self, sig: &bi::Signature) -> Result<(), Error> {
        self.ty(&sig.ends.left.param.ty)?;
        self.ty(&sig.ends.right.param.ty)
    }

    fn ty(&mut self, ty: &types::Type) -> Result<(), Error> {
        match ty {
            types::Type::Named(name) => self.type_name(name),
            types::Type::Int(_) | types::Type::Refined(_) => {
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
            bi::ValueKind::Variant(v) => self.name(&v.enum_name, Kind::Enum),
            bi::ValueKind::Struct(s) => {
                self.name(&s.name, Kind::Struct)?;
                s.fields
                    .iter()
                    .filter_map(|f| f.value.as_ref())
                    .try_for_each(|v| self.value(v))
            }
            bi::ValueKind::Tuple(elems) => elems.iter().try_for_each(|e| self.value(e)),
            bi::ValueKind::Default(e) => self.expr(e),
            bi::ValueKind::Apply(apply) => {
                match &apply.map {
                    bi::Map::Declared(name) => self.callee(name)?,
                    bi::Map::Operation(_) => self.refined(),
                }
                self.value(&apply.arg)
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
            bi::ExprKind::Variant(v) => self.name(&v.enum_name, Kind::Enum),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The modules `src` refers to, beside a corpus of three other modules.
    fn refs_of(src: &str) -> Result<Vec<String>, Error> {
        let mut program = Program::new();
        program
            .add_text(
                "types",
                "struct Gpr { index: bits(5) } enum Shift { Lsl } extern type Opaque;",
            )
            .unwrap();
        program
            .add_text(
                "operands",
                "mapping encdec_gpr (reg: Gpr) <-> (r: bits(5)) { Gpr { index: r } <-> r, }",
            )
            .unwrap();
        program
            .add_text(
                "header",
                "extern mapping encdec_reg (reg: Gpr) <-> (r: bits(5));",
            )
            .unwrap();
        let id = program.add_text("under_test", src).unwrap();

        Ok(referenced_modules(&program, id)?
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
    fn test_extern_call_reaches_ends() {
        // The clause names no Gpr, but the check of the call names its ends.
        let refs =
            refs_of("mapping m (a: bits(5)) <-> (b: bits(5)) { encdec_reg(a) <-> b, }").unwrap();

        assert_eq!(refs, ["header", "prim", "types"]);
    }

    #[test]
    fn test_variant_reaches_enum_module() {
        let refs =
            refs_of("mapping m (s: Shift) <-> (t: Shift) { Shift::Lsl <-> Shift::Lsl, }").unwrap();

        assert_eq!(refs, ["types"]);
    }

    #[test]
    fn test_width_reaches_prim() {
        // Reached through a declared width, and through a literal the emitter
        // wraps.
        assert_eq!(refs_of("struct S { f: bits(2) }").unwrap(), ["prim"]);
        assert_eq!(
            refs_of("mapping m (a: bits(2)) <-> (b: bits(2)) { a <-> 0b01, }").unwrap(),
            ["prim"],
        );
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

    #[test]
    fn test_rejects_wrong_referent() {
        let err = refs_of("mapping m (a: Opaque) <-> (b: bits(1)) { Opaque { f: x } <-> x, }")
            .unwrap_err();

        assert_eq!(
            err.message,
            "Opaque names an extern type, where a struct is expected",
        );
    }
}
