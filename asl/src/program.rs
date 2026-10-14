//! An exported program, indexed for lookup by name.
//!
//! [`Reader`] streams declarations in the order the export writes them.
//! Analysing a program means asking for one by name instead: the subprogram a
//! call reaches, the value a constant folded to, what a named type stands for,
//! whether a name is the machine's state.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use indexmap::IndexMap;

use crate::ast::{Decl, Func, GlobalDecl, Identifier, Literal, Ty};
use crate::reader::{Environment, Reader};

/// Read buffer for the export, which is read once from end to end.
const READ_BUFFER: usize = 1 << 20;

/// The name a subprogram was written with, and which of its overloads it is.
///
/// Type checking gives a name's overloads distinct names, appending a dash and
/// a number, so the getter and setter of `SP` are declared as `SP` and `SP-1`.
/// A consumer reporting what it read reports the name as written in the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// A name ASL declares once.
    Plain(Identifier),
    Overloaded(Overload),
}

impl Resolution {
    /// The name as written in the source.
    pub fn name(&self) -> &Identifier {
        match self {
            Resolution::Plain(name) => name,
            Resolution::Overloaded(overload) => &overload.name,
        }
    }
}

/// One of several subprograms sharing a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overload {
    pub name: Identifier,
    /// The overload number type checking assigns.
    ///
    /// Type checking numbers a name's overloads in the order it checks them,
    /// dependencies first, which need not be the order the source declares
    /// them in.
    pub index: usize,
}

/// The declarations of an exported program, indexed by name.
#[derive(Debug)]
pub struct Program {
    environment: Environment,
    funcs: HashMap<Identifier, Func>,
    types: HashMap<Identifier, Ty>,
    globals: HashMap<Identifier, GlobalDecl>,
    resolutions: HashMap<Identifier, Resolution>,
}

impl Program {
    /// Read a program from an export.
    pub fn open(path: &Path) -> Result<Program> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        Program::read(BufReader::with_capacity(READ_BUFFER, file))
            .with_context(|| format!("reading {}", path.display()))
    }

    /// Read a program from the text of an export.
    pub fn read<R: BufRead>(source: R) -> Result<Program> {
        let reader = Reader::open(source).context("reading the environment")?;
        let environment = reader.environment().clone();
        let mut program = Program {
            resolutions: resolutions(&environment.overloads)?,
            environment,
            funcs: HashMap::new(),
            types: HashMap::new(),
            globals: HashMap::new(),
        };
        for declaration in reader {
            match declaration? {
                // A name declared twice would be indexed as whichever came
                // last, so it is rejected instead. Type checking resolves
                // overloads by renaming, so a name reaching here is unique.
                Decl::Func(func) => {
                    let name = func.name.clone();
                    if program.funcs.insert(name.clone(), func).is_some() {
                        bail!("the export declares the subprogram {name} twice");
                    }
                }
                Decl::TypeDecl(name, ty) => {
                    if program.types.insert(name.clone(), ty).is_some() {
                        bail!("the export declares the type {name} twice");
                    }
                }
                Decl::GlobalStorage(global) => {
                    let name = global.name.clone();
                    if program.globals.insert(name.clone(), global).is_some() {
                        bail!("the export declares the global {name} twice");
                    }
                }
                // Type checking discards pragmas.
                Decl::Pragma(_, _) => {}
            }
        }
        program.check_resolutions()?;
        program.resolve_type_names()?;
        Ok(program)
    }

    /// Replace named types with their underlying types.
    ///
    /// Note that we do see chains of aliases in the architecture, for example
    /// in system register types. Therefore, we follow chains of names to the
    /// underlying type, and reject cycles.
    fn resolve_type_names(&mut self) -> Result<()> {
        let aliases = self
            .types
            .iter()
            .filter(|(_, ty)| ty.as_named().is_some())
            .map(|(name, ty)| Ok((name.clone(), self.underlying(name, ty)?.clone())))
            .collect::<Result<Vec<_>>>()?;
        self.types.extend(aliases);
        Ok(())
    }

    /// The type underlying a named type, following chains of aliases.
    fn underlying<'a>(&'a self, name: &str, ty: &'a Ty) -> Result<&'a Ty> {
        let mut ty = ty;
        // No chain can be longer than the table, so one that is has a cycle.
        for _ in 0..self.types.len() {
            let Some(next) = ty.as_named() else {
                return Ok(ty);
            };
            ty = self.types.get(next).with_context(|| {
                format!("the type {name} stands for {next}, which is not declared")
            })?;
        }
        bail!("the type {name} stands for a cycle of names")
    }

    /// Check that the overload table lists exactly the declared subprograms.
    ///
    /// Only then does every subprogram resolve. Where the two disagree the
    /// export is rejected, so a subprogram that resolves to nothing cannot
    /// reach a consumer as a gap in what it read.
    fn check_resolutions(&self) -> Result<()> {
        for name in self.funcs.keys() {
            if !self.resolutions.contains_key(name) {
                bail!("the overload table does not list the subprogram {name}");
            }
        }
        for name in self.resolutions.keys() {
            if !self.funcs.contains_key(name) {
                bail!("the overload table lists {name}, which declares no subprogram");
            }
        }
        Ok(())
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

    /// The type referred to by a name.
    ///
    /// Chains of aliases are followed to the underlying type.
    pub fn named_type(&self, name: &str) -> Option<&Ty> {
        self.types.get(name)
    }

    /// The labels of the enumeration a type name refers to.
    pub fn enum_labels(&self, name: &str) -> Option<&[Identifier]> {
        match self.named_type(name)? {
            Ty::Enum(labels) => Some(labels),
            _ => None,
        }
    }

    /// The global storage a name declares.
    pub fn global(&self, name: &str) -> Option<&GlobalDecl> {
        self.globals.get(name)
    }

    /// What the declared name of a subprogram was written as.
    pub fn resolve(&self, name: &str) -> Option<&Resolution> {
        self.resolutions.get(name)
    }

    /// The names a source name's overloads are declared under, by overload
    /// number.
    pub fn overloads(&self, name: &str) -> Option<&[Identifier]> {
        self.environment.overloads.get(name).map(Vec::as_slice)
    }
}

/// Invert the overload table into a resolution for each name it lists.
///
/// The table maps each name written in the source to the names its overloads
/// are declared under, so reading it backwards answers what a declaration was
/// written as. A group of one member is the plain case.
fn resolutions(
    overloads: &IndexMap<Identifier, Vec<Identifier>>,
) -> Result<HashMap<Identifier, Resolution>> {
    let mut resolutions = HashMap::new();
    for (name, members) in overloads {
        for (index, member) in members.iter().enumerate() {
            let resolution = if members.len() == 1 {
                Resolution::Plain(name.clone())
            } else {
                Resolution::Overloaded(Overload {
                    name: name.clone(),
                    index,
                })
            };
            // Listed under a second name, or twice under this one. Either way
            // there is no single name it was written with.
            if resolutions.insert(member.clone(), resolution).is_some() {
                bail!("the overload table lists {member} more than once");
            }
        }
    }
    Ok(resolutions)
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{Overload, Program, Resolution};
    use crate::ast::{GlobalDeclKeyword, Literal, Ty};

    /// An environment naming a subprogram declared once and a pair of overloads.
    fn environment() -> Value {
        json!({
            "constants": {"LOG2_TAG_GRANULE": {"int": "4"}},
            "overloads": {"AddWithCarry": ["AddWithCarry"], "X": ["X", "X-1"]}
        })
    }

    /// A subprogram of the given name, with an empty body.
    fn func(name: &str) -> Value {
        json!({"func": {
            "name": name,
            "parameters": [],
            "args": [],
            "body": {"asl": "pass"},
            "return_type": null,
            "subprogram_type": "procedure",
            "recurse_limit": null,
            "qualifier": null,
            "override_info": null
        }})
    }

    /// One declaration of each kind, and the subprograms the environment lists.
    fn declarations() -> Vec<Value> {
        vec![
            json!({"type_decl": ["ShiftType", {"enum": ["ShiftType_LSL", "ShiftType_LSR"]}]}),
            json!({"global_storage": {
                "keyword": "var",
                "name": "PSTATE",
                "ty": {"named": "ProcState"},
                "initial_value": null
            }}),
            func("AddWithCarry"),
            func("X"),
            func("X-1"),
        ]
    }

    /// The text of an export written from an environment and its declarations.
    fn export(environment: Value, declarations: Vec<Value>) -> String {
        std::iter::once(environment)
            .chain(declarations)
            .map(|line| line.to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn program() -> Program {
        let export = export(environment(), declarations());
        Program::read(export.as_bytes()).expect("reading the export")
    }

    /// Reading the export fails, reporting the expected cause.
    fn assert_rejects(environment: Value, declarations: Vec<Value>, expected: &str) {
        let export = export(environment, declarations);
        let err = Program::read(export.as_bytes()).expect_err("the export is rejected");
        let reported = format!("{err:#}");
        assert!(reported.contains(expected), "{reported}");
    }

    #[test]
    fn test_indexes_declarations() {
        let program = program();
        assert!(program.func("AddWithCarry").is_some());
        assert_eq!(program.funcs().count(), 3);
        assert!(program.named_type("ShiftType").is_some());
    }

    /// A global is indexed under its own name and nothing else.
    #[test]
    fn test_indexes_globals() {
        let program = program();
        let global = program.global("PSTATE").expect("PSTATE is a global");
        assert_eq!(global.keyword, GlobalDeclKeyword::Var);
        assert_eq!(global.ty, Some(Ty::Named("ProcState".to_string())));
        assert!(program.global("AddWithCarry").is_none());
        assert!(program.func("PSTATE").is_none());
        assert!(program.named_type("PSTATE").is_none());
    }

    /// A name declared twice is rejected rather than indexed as the last one.
    #[test]
    fn test_rejects_duplicates() {
        let mut declarations = declarations();
        declarations.push(func("AddWithCarry"));
        assert_rejects(environment(), declarations, "twice");
    }

    /// A chain of aliases resolves to the underlying type, since the
    /// architecture declares its system register types that way.
    #[test]
    fn test_resolves_type_names() {
        let mut declarations = declarations();
        declarations.push(json!({"type_decl": ["ESR_EL1_Type", {"named": "ShiftType"}]}));
        declarations.push(json!({"type_decl": ["ESRType", {"named": "ESR_EL1_Type"}]}));
        let program = Program::read(export(environment(), declarations).as_bytes())
            .expect("reading the export");
        assert_eq!(
            program.named_type("ESRType"),
            program.named_type("ShiftType")
        );
    }

    #[test]
    fn test_lists_enum_labels() {
        let program = program();
        assert_eq!(
            program.enum_labels("ShiftType"),
            Some(["ShiftType_LSL".to_string(), "ShiftType_LSR".to_string()].as_slice())
        );
        assert!(program.enum_labels("AddWithCarry").is_none());
    }

    #[test]
    fn test_rejects_type_name_cycle() {
        let mut declarations = declarations();
        declarations.push(json!({"type_decl": ["Ouroboros", {"named": "Ouroboros"}]}));
        assert_rejects(environment(), declarations, "a cycle of names");
    }

    #[test]
    fn test_folded_constants() {
        assert_eq!(
            program().constant("LOG2_TAG_GRANULE"),
            Some(&Literal::Int(4.into()))
        );
    }

    #[test]
    fn test_resolves_plain() {
        assert_eq!(
            program().resolve("AddWithCarry"),
            Some(&Resolution::Plain("AddWithCarry".to_string()))
        );
    }

    #[test]
    fn test_resolves_overloads() {
        let program = program();
        let overload = |index| {
            Some(Resolution::Overloaded(Overload {
                name: "X".to_string(),
                index,
            }))
        };
        assert_eq!(program.resolve("X"), overload(0).as_ref());
        assert_eq!(program.resolve("X-1"), overload(1).as_ref());
    }

    #[test]
    fn test_lists_overloads() {
        let program = program();
        assert_eq!(
            program.overloads("X"),
            Some(["X".to_string(), "X-1".to_string()].as_slice())
        );
        assert_eq!(
            program.overloads("AddWithCarry"),
            Some(["AddWithCarry".to_string()].as_slice())
        );
        // A declared name is not a source name.
        assert!(program.overloads("X-1").is_none());
    }

    /// Names that declare no subprogram resolve to nothing.
    #[test]
    fn test_resolves_unknown() {
        let program = program();
        assert!(program.resolve("PSTATE").is_none());
        assert!(program.resolve("ShiftType").is_none());
    }

    /// A subprogram the overload table leaves out would resolve to nothing.
    #[test]
    fn test_rejects_unlisted_subprogram() {
        let mut declarations = declarations();
        declarations.push(func("Unlisted"));
        assert_rejects(
            environment(),
            declarations,
            "does not list the subprogram Unlisted",
        );
    }

    /// A name the overload table lists but the export never declares.
    #[test]
    fn test_rejects_undeclared_overload() {
        let mut environment = environment();
        environment["overloads"]["X"] = json!(["X", "X-1", "X-2"]);
        assert_rejects(
            environment,
            declarations(),
            "lists X-2, which declares no subprogram",
        );
    }

    /// A name listed under two source names has no single resolution.
    #[test]
    fn test_rejects_repeated_overload() {
        let mut environment = environment();
        environment["overloads"]["Y"] = json!(["X-1"]);
        assert_rejects(environment, declarations(), "lists X-1 more than once");
    }

    /// Nor has a name listed twice under one source name.
    #[test]
    fn test_rejects_repeated_member() {
        let mut environment = environment();
        environment["overloads"]["X"] = json!(["X", "X-1", "X-1"]);
        assert_rejects(environment, declarations(), "lists X-1 more than once");
    }
}
