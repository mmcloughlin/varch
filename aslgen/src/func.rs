//! An instruction class as an ASL function, and the signature it declares.

use std::cmp::Reverse;
use std::fmt;

use mra::spec::{Field, InstFormSect, Instruction, InstructionClass, Pseudocode};

/// Generated function names carry this prefix, keeping them clear of the
/// pseudocode they call into.
const PREFIX: &str = "instr_";

/// How far a function body is indented.
const INDENT: &str = "    ";

/// The name a class's function goes by, and the fields it takes.
#[derive(Debug, Clone)]
pub struct Signature {
    pub name: String,
    pub params: Vec<Param>,
}

/// A parameter of the function, standing for one encoding field.
#[derive(Debug, Clone)]
pub struct Param {
    pub name: String,
    pub width: usize,
}

/// An ASL function, rendered from one class of an instruction page.
#[derive(Debug, Clone)]
pub struct Func {
    signature: Signature,
    decode: Vec<String>,
    post_decode: Option<Vec<String>>,
    execute: Vec<String>,
}

impl Signature {
    /// Derive the signature of a class's function.
    pub fn from_class(
        page: &InstFormSect,
        instruction: &Instruction,
        class: &InstructionClass,
    ) -> Self {
        Self {
            name: name(page, instruction, class),
            params: params(class),
        }
    }
}

impl fmt::Display for Signature {
    /// The declaration as ASL, without the `func` keyword.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let params: Vec<String> = self
            .params
            .iter()
            .map(|param| format!("{} : bits({})", param.name, param.width))
            .collect();
        write!(f, "{}({})", self.name, params.join(", "))
    }
}

impl Func {
    /// Render a class as a function.
    pub fn from_class(
        page: &InstFormSect,
        instruction: &Instruction,
        class: &InstructionClass,
    ) -> Self {
        Self {
            signature: Signature::from_class(page, instruction, class),
            decode: body(&class.decode),
            post_decode: instruction.shared_decode.as_ref().map(body),
            execute: body(&instruction.operation),
        }
    }

    /// The name the function goes by.
    pub fn name(&self) -> &str {
        &self.signature.name
    }
}

impl fmt::Display for Func {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // The section comments and their order follow herdtools' bundler,
        // which generates the file this replaces, so that its output and ours
        // can be compared function by function.
        writeln!(f, "func {}", self.signature)?;
        writeln!(f, "begin")?;
        section(f, "decode", &self.decode)?;
        if let Some(post_decode) = &self.post_decode {
            writeln!(f)?;
            section(f, "post decode", post_decode)?;
        }
        writeln!(f)?;
        section(f, "execute", &self.execute)?;
        write!(f, "end;")
    }
}

/// Derive the name a class's function goes by.
///
/// The page's file stem names the instruction. A page holding more than one
/// class needs the class as well to tell its functions apart.
fn name(page: &InstFormSect, instruction: &Instruction, class: &InstructionClass) -> String {
    let stem = page.id.to_lowercase();
    if instruction.classes.len() > 1 {
        format!("{PREFIX}{stem}_{}", class.class.id)
    } else {
        format!("{PREFIX}{stem}")
    }
}

/// Derive a function's parameters from the class's register diagram.
///
/// Every named box becomes one, most significant first, whether or not the
/// class fixes its value. An unnamed box is an opcode bit with no name to
/// bind.
fn params(class: &InstructionClass) -> Vec<Param> {
    let mut fields: Vec<&Field> = class
        .class
        .reg_diagram
        .fields()
        .filter(|field| field.name.is_some())
        .collect();
    fields.sort_by_key(|field| Reverse(field.high_bit));
    fields
        .iter()
        .filter_map(|field| {
            Some(Param {
                name: field.name.clone()?,
                width: field.width,
            })
        })
        .collect()
}

/// Split a section's pseudocode into lines.
///
/// Blank lines around it go, since the section framing supplies its own
/// spacing. Everything within is Arm's text untouched.
fn body(code: &Pseudocode) -> Vec<String> {
    code.text().trim().lines().map(str::to_string).collect()
}

/// Write one labelled section of a function body.
fn section(f: &mut fmt::Formatter<'_>, name: &str, body: &[String]) -> fmt::Result {
    writeln!(f, "{INDENT}// beginning of {name} section")?;
    for line in body {
        if line.trim().is_empty() {
            writeln!(f)?;
        } else {
            writeln!(f, "{INDENT}{line}")?;
        }
    }
    writeln!(f, "{INDENT}// end of {name} section")
}
