//! What an instruction is called.
//!
//! The registry names no instruction. RFC 9669 Section 4.1 writes one as a
//! triple, "{ADD, X, ALU}, where 'code' = ADD, 'source' = X, and 'class' =
//! ALU", so an entry's name is that triple with the braces and commas turned
//! into underscores: `ADD_X_ALU`. The three parts come from three tables.
//! The class and the source are read off the opcode's parts alone, from
//! Table 3, of which these are two of the eight rows,
//!
//! ```text
//! +=======+=======+=================================+===========+
//! | class | Value | Description                     | Reference |
//! +=======+=======+=================================+===========+
//!   ...
//! +-------+-------+---------------------------------+-----------+
//! | ALU   | 0x4   | 32-bit arithmetic operations    | Section 4 |
//! +-------+-------+---------------------------------+-----------+
//!   ...
//! +-------+-------+---------------------------------+-----------+
//! | ALU64 | 0x7   | 64-bit arithmetic operations    | Section 4 |
//! +-------+-------+---------------------------------+-----------+
//! ```
//!
//! and Table 4, whole:
//!
//! ```text
//! +========+=======+==========================================+
//! | source | Value | Description                              |
//! +========+=======+==========================================+
//! | K      | 0     | use 32-bit 'imm' value as source operand |
//! +--------+-------+------------------------------------------+
//! | X      | 1     | use 'src_reg' register value as source   |
//! |        |       | operand                                  |
//! +--------+-------+------------------------------------------+
//! ```
//!
//! The operation takes the code and the offset the registry pins, since in
//! Table 5 two pairs of operations share a code and the sign-extending moves
//! share one with the move. Five of its seventeen rows:
//!
//! ```text
//! +=======+======+=========+=======================================+
//! | Name  | code | offset  | Description                           |
//! +=======+======+=========+=======================================+
//! | ADD   | 0x0  | 0       | dst += src                            |
//! +-------+------+---------+---------------------------------------+
//!   ...
//! +-------+------+---------+---------------------------------------+
//! | DIV   | 0x3  | 0       | dst = (src != 0) ? (dst / src) : 0    |
//! +-------+------+---------+---------------------------------------+
//! | SDIV  | 0x3  | 1       | dst = (src != 0) ? (dst s/ src) : 0   |
//! +-------+------+---------+---------------------------------------+
//!   ...
//! +-------+------+---------+---------------------------------------+
//! | MOV   | 0xb  | 0       | dst = src                             |
//! +-------+------+---------+---------------------------------------+
//! | MOVSX | 0xb  | 8/16/32 | dst = (s8,s16,s32)src                 |
//! +-------+------+---------+---------------------------------------+
//!   ...
//! ```
//!
//! Where a row lists several offsets the name carries the one the registry
//! pinned, fused to the operation: `MOVSX8_X_ALU64`.

use anyhow::{Context as _, Result, bail};
use bpfiana::spec::{Constraint, Instruction};
use bpfrfc::spec::{ArithmeticOp, Class, Document, Source};

use crate::layout;

/// The tables naming what an opcode's parts select.
#[derive(Debug)]
pub struct Names {
    classes: Vec<Class>,
    sources: Vec<Source>,
    arithmetic: Vec<ArithmeticOp>,
}

impl Names {
    /// Read the naming tables out of the document.
    pub fn read(document: &Document) -> Result<Names> {
        Ok(Names {
            classes: document.classes()?,
            sources: document.sources()?,
            arithmetic: document.arithmetic()?,
        })
    }

    /// What the instruction is called, or nothing where it is not one this
    /// names.
    pub fn encoding(&self, instruction: &Instruction) -> Result<Option<String>> {
        // Keep the arithmetic classes.
        let opcode = u64::from(instruction.opcode);
        let class = self.class(layout::CLASS.extract(opcode))?;
        if class.name != "ALU" && class.name != "ALU64" {
            return Ok(None);
        }

        // Find the operation by its code and the offset the row pins.
        let Constraint::Fixed(offset) = instruction.offset else {
            bail!(
                "arithmetic opcode {:#04x} leaves its offset free",
                instruction.opcode
            );
        };
        let operation = self.operation(layout::CODE.extract(opcode), offset)?;
        // The byte swaps take their source names from Table 6 rather than
        // Table 4.
        if operation.name == "END" {
            return Ok(None);
        }

        // Assemble the triple, the offset telling apart the rows that share
        // an operation.
        let source = self.source(layout::SOURCE.extract(opcode))?;
        let operation = if operation.offsets.len() > 1 {
            format!("{}{offset}", operation.name)
        } else {
            operation.name.clone()
        };
        Ok(Some(format!("{operation}_{}_{}", source.name, class.name)))
    }

    /// The class a value of the opcode's class part selects.
    fn class(&self, value: u64) -> Result<&Class> {
        self.classes
            .iter()
            .find(|class| u64::from(class.value) == value)
            .with_context(|| format!("class {value:#x} selects nothing"))
    }

    /// The source operand location the opcode's source bit selects.
    fn source(&self, value: u64) -> Result<&Source> {
        self.sources
            .iter()
            .find(|source| u64::from(source.value) == value)
            .with_context(|| format!("source {value} selects nothing"))
    }

    /// The arithmetic operation a code selects at an offset.
    fn operation(&self, code: u64, offset: u32) -> Result<&ArithmeticOp> {
        self.arithmetic
            .iter()
            .find(|op| u64::from(op.code) == code && op.offsets.contains(&offset))
            .with_context(|| {
                format!("no arithmetic operation has code {code:#x} at offset {offset}")
            })
    }
}
