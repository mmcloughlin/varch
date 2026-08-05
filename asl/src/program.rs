//! An exported program, indexed for lookup by name.
//!
//! [`Reader`] streams declarations in the order the export writes them.
//! Analysing a program means asking for one by name instead: the subprogram a
//! call reaches, the value a constant folded to, what a named type stands for.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context as _, Result};

use crate::ast::{Decl, Func, Identifier, Literal, Ty};
use crate::reader::{Environment, Reader};

/// Read buffer for the export, which is read once from end to end.
const READ_BUFFER: usize = 1 << 20;

/// The declarations of an exported program, indexed by name.
///
/// Global storage is left out. A type-checked tree already carries what its
/// declaration would say: a read of state carries its own type, and a folded
/// constant's value is in the environment. [`Reader`] streams every
/// declaration.
#[derive(Debug)]
pub struct Program {
    environment: Environment,
    funcs: HashMap<Identifier, Func>,
    types: HashMap<Identifier, Ty>,
}

impl Program {
    /// Read a program from an export.
    pub fn open(path: &Path) -> Result<Program> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        Program::read(BufReader::with_capacity(READ_BUFFER, file))
            .with_context(|| format!("reading {}", path.display()))
    }

    /// Read a program from the text of an export.
    fn read<R: BufRead>(source: R) -> Result<Program> {
        let reader = Reader::open(source).context("reading the environment")?;
        let mut program = Program {
            environment: reader.environment().clone(),
            funcs: HashMap::new(),
            types: HashMap::new(),
        };
        for declaration in reader {
            match declaration? {
                Decl::Func(func) => {
                    program.funcs.insert(func.name.clone(), func);
                }
                Decl::TypeDecl(name, ty) => {
                    program.types.insert(name, ty);
                }
                // Storage is the machine's state rather than a declaration
                // to look up, and type checking discards pragmas.
                Decl::GlobalStorage(_) | Decl::Pragma(_, _) => {}
            }
        }
        Ok(program)
    }

    /// The subprogram a name declares.
    pub fn func(&self, name: &str) -> Option<&Func> {
        self.funcs.get(name)
    }

    /// Every subprogram the program declares.
    pub fn funcs(&self) -> impl Iterator<Item = &Func> {
        self.funcs.values()
    }

    /// The value a global constant folded to.
    pub fn constant(&self, name: &str) -> Option<&Literal> {
        self.environment.constants.get(name)
    }

    /// What a named type stands for.
    pub fn named_type(&self, name: &str) -> Option<&Ty> {
        self.types.get(name)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::Program;
    use crate::ast::Literal;

    /// An environment, and one declaration of each kind the export holds.
    fn export() -> String {
        [
            json!({
                "constants": {"LOG2_TAG_GRANULE": {"int": "4"}},
                "overloads": {}
            }),
            json!({"type_decl": ["ShiftType", {"enum": ["ShiftType_LSL", "ShiftType_LSR"]}]}),
            json!({"global_storage": {
                "keyword": "var",
                "name": "PSTATE",
                "ty": {"named": "ProcState"},
                "initial_value": null
            }}),
            json!({"func": {
                "name": "AddWithCarry",
                "parameters": [],
                "args": [],
                "body": {"asl": "pass"},
                "return_type": null,
                "subprogram_type": "procedure",
                "recurse_limit": null,
                "qualifier": null,
                "override_info": null
            }}),
        ]
        .map(|line| line.to_string())
        .join("\n")
    }

    fn program() -> Program {
        Program::read(export().as_bytes()).expect("reading the export")
    }

    #[test]
    fn test_indexes_declarations() {
        let program = program();
        assert!(program.func("AddWithCarry").is_some());
        assert_eq!(program.funcs().count(), 1);
        assert!(program.named_type("ShiftType").is_some());
    }

    /// Global storage is read past rather than rejected, and indexed nowhere.
    #[test]
    fn test_skips_global_storage() {
        let program = program();
        assert!(program.func("PSTATE").is_none());
        assert!(program.named_type("PSTATE").is_none());
    }

    #[test]
    fn test_folded_constants() {
        assert_eq!(
            program().constant("LOG2_TAG_GRANULE"),
            Some(&Literal::Int(4.into()))
        );
    }
}
