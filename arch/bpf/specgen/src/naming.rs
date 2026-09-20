//! Determine BPF instruction names from registry and RFC tables.
//!
//! The standards do not explicitly name instructions. RFC 9669 Section 4.1
//! writes one as a triple, "{ADD, X, ALU}, where 'code' = ADD, 'source' = X,
//! and 'class' = ALU". In the common case, an entry's name is that triple with
//! the braces and commas turned into underscores: `ADD_X_ALU`. Where a row of
//! the operation table lists several offsets, the name carries the one the
//! registry fixes, fused to the operation: `MOVSX8_X_ALU64`.

use anyhow::{Context as _, Result, bail};
use bpf_iana::spec::{Constraint, Instruction};
use bpf_rfc::spec::{ArithmeticOp, Class, Document, Source};

use crate::layout::Field;

/// The tables naming what an opcode's parts select.
#[derive(Debug)]
pub struct Tables {
    /// Table 3, "Instruction Class".
    ///
    /// ```text
    /// +=======+=======+=================================+===========+
    /// | class | Value | Description                     | Reference |
    /// +=======+=======+=================================+===========+
    ///   ...
    /// +-------+-------+---------------------------------+-----------+
    /// | ALU   | 0x4   | 32-bit arithmetic operations    | Section 4 |
    /// +-------+-------+---------------------------------+-----------+
    ///   ...
    /// +-------+-------+---------------------------------+-----------+
    /// | ALU64 | 0x7   | 64-bit arithmetic operations    | Section 4 |
    /// +-------+-------+---------------------------------+-----------+
    /// ```
    classes: Vec<Class>,
    /// Table 4, "Source Operand Location".
    ///
    /// ```text
    /// +========+=======+==========================================+
    /// | source | Value | Description                              |
    /// +========+=======+==========================================+
    /// | K      | 0     | use 32-bit 'imm' value as source operand |
    /// +--------+-------+------------------------------------------+
    /// | X      | 1     | use 'src_reg' register value as source   |
    /// |        |       | operand                                  |
    /// +--------+-------+------------------------------------------+
    /// ```
    sources: Vec<Source>,
    /// Table 5, "Arithmetic Instructions".
    ///
    /// ```text
    /// +=======+======+=========+=======================================+
    /// | Name  | code | offset  | Description                           |
    /// +=======+======+=========+=======================================+
    /// | ADD   | 0x0  | 0       | dst += src                            |
    /// +-------+------+---------+---------------------------------------+
    ///   ...
    /// +-------+------+---------+---------------------------------------+
    /// | DIV   | 0x3  | 0       | dst = (src != 0) ? (dst / src) : 0    |
    /// +-------+------+---------+---------------------------------------+
    /// | SDIV  | 0x3  | 1       | dst = (src != 0) ? (dst s/ src) : 0   |
    /// +-------+------+---------+---------------------------------------+
    ///   ...
    /// +-------+------+---------+---------------------------------------+
    /// | MOV   | 0xb  | 0       | dst = src                             |
    /// +-------+------+---------+---------------------------------------+
    /// | MOVSX | 0xb  | 8/16/32 | dst = (s8,s16,s32)src                 |
    /// +-------+------+---------+---------------------------------------+
    ///   ...
    /// ```
    ///
    /// Two pairs of operations share a code, and the sign-extending moves
    /// share one with the move, so a lookup takes the offset too.
    arithmetic: Vec<ArithmeticOp>,
}

impl Tables {
    /// Read the tables from the RFC.
    pub fn from_document(document: &Document) -> Result<Tables> {
        Ok(Tables {
            classes: document.classes()?,
            sources: document.sources()?,
            arithmetic: document.arithmetic()?,
        })
    }

    /// Derive the name of an instruction from the tables.
    pub fn encoding_name(&self, instruction: &Instruction) -> Result<Option<String>> {
        // Keep only the arithmetic classes.
        let opcode = u64::from(instruction.opcode);
        let class = self.find_class(Field::CLASS.extract(opcode))?;
        if class.name != "ALU" && class.name != "ALU64" {
            return Ok(None);
        }

        // Find the operation by its code and the offset the row fixes.
        let Constraint::Fixed(offset) = instruction.offset else {
            bail!(
                "arithmetic opcode {:#04x} leaves its offset free",
                instruction.opcode
            );
        };
        let operation = self.find_operation(Field::CODE.extract(opcode), offset)?;

        // Arithmetic instructions `END` (endian, for byte swaps) are not handled.
        if operation.name == "END" {
            return Ok(None);
        }

        // Assemble the triple.
        let source = self.find_source(Field::SOURCE.extract(opcode))?;
        let operation = if operation.offsets.len() > 1 {
            format!("{}{offset}", operation.name)
        } else {
            operation.name.clone()
        };
        Ok(Some(format!("{operation}_{}_{}", source.name, class.name)))
    }

    /// The RFC's name for a value of the field, where it gives one.
    pub fn field_value_name(&self, field: &Field, value: u64) -> Result<Option<&str>> {
        Ok(match *field {
            Field::CLASS => Some(self.find_class(value)?.name.as_str()),
            Field::SOURCE => Some(self.find_source(value)?.name.as_str()),
            _ => None,
        })
    }

    /// The class the opcode's class part selects.
    fn find_class(&self, value: u64) -> Result<&Class> {
        self.classes
            .iter()
            .find(|class| u64::from(class.value) == value)
            .with_context(|| format!("class {value:#x} selects nothing"))
    }

    /// The source the opcode's source bit selects.
    fn find_source(&self, value: u64) -> Result<&Source> {
        self.sources
            .iter()
            .find(|source| u64::from(source.value) == value)
            .with_context(|| format!("source {value} selects nothing"))
    }

    /// The arithmetic operation a code selects at an offset.
    fn find_operation(&self, code: u64, offset: u32) -> Result<&ArithmeticOp> {
        self.arithmetic
            .iter()
            .find(|op| u64::from(op.code) == code && op.offsets.contains(&offset))
            .with_context(|| {
                format!("no arithmetic operation has code {code:#x} at offset {offset}")
            })
    }
}
