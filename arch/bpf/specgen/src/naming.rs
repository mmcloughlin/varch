//! Determine BPF instruction names from registry and RFC tables.
//!
//! The standards do not explicitly name instructions. RFC 9669 Section 4.1
//! writes one as a triple, "{ADD, X, ALU}, where 'code' = ADD, 'source' = X,
//! and 'class' = ALU". In the common case, an entry's name is that triple with
//! the braces and commas turned into underscores: `ADD_X_ALU`. Where rows
//! share a triple, the operation carries the value that differs: the offset in
//! `MOVSX8_X_ALU64`, the source register in `CALL1_K_JMP`.

use anyhow::{Context as _, Result, bail};
use bpf_iana::spec::{Constraint, Instruction};
use bpf_rfc::spec::{ArithmeticOp, Class, Document, JumpOp, Source};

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
    /// share one with the move, so finding a row takes the offset as well as
    /// the code.
    arithmetic: Vec<ArithmeticOp>,
    /// Table 7, "Jump Instructions".
    ///
    /// ```text
    /// +======+=======+=========+======================+================+
    /// | code | Value | src_reg | Description          | Notes          |
    /// +======+=======+=========+======================+================+
    /// | JA   | 0x0   | 0x0     | PC += offset         | {JA, K, JMP}   |
    /// |      |       |         |                      | only           |
    /// +------+-------+---------+----------------------+----------------+
    /// | JA   | 0x0   | 0x0     | PC += imm            | {JA, K, JMP32} |
    /// |      |       |         |                      | only           |
    /// +------+-------+---------+----------------------+----------------+
    /// | JEQ  | 0x1   | any     | PC += offset if dst  |                |
    /// |      |       |         | == src               |                |
    /// +------+-------+---------+----------------------+----------------+
    ///   ...
    /// +------+-------+---------+----------------------+----------------+
    /// | CALL | 0x8   | 0x0     | call helper function | {CALL, K, JMP} |
    /// |      |       |         | by static ID         | only, see      |
    /// |      |       |         |                      | Section 4.3.1  |
    /// +------+-------+---------+----------------------+----------------+
    /// | CALL | 0x8   | 0x1     | call PC += imm       | {CALL, K, JMP} |
    /// |      |       |         |                      | only, see      |
    /// |      |       |         |                      | Section 4.3.2  |
    /// +------+-------+---------+----------------------+----------------+
    ///   ...
    /// ```
    ///
    /// RFC 9669 Section 4.3: "The JMP class permits a 16-bit jump offset
    /// specified by the 'offset' field, whereas the JMP32 class permits a
    /// 32-bit jump offset specified by the 'imm' field." The three `CALL`
    /// rows share a code and differ by source register, so finding a row takes
    /// the register as well as the code.
    jumps: Vec<JumpOp>,
}

impl Tables {
    /// Read the tables from the RFC.
    pub fn from_document(document: &Document) -> Result<Tables> {
        Ok(Tables {
            classes: document.classes()?,
            sources: document.sources()?,
            arithmetic: document.arithmetic()?,
            jumps: document.jumps()?,
        })
    }

    /// Derive the name of an instruction from the tables.
    pub fn encoding_name(&self, instruction: &Instruction) -> Result<Option<String>> {
        // Find the operation in the table for its class.
        let opcode = u64::from(instruction.opcode);
        let code = Field::CODE.extract(opcode);
        let class = self.find_class(Field::CLASS.extract(opcode))?;
        let operation = match class.name.as_str() {
            "ALU" | "ALU64" => self.arithmetic_name(code, instruction)?,
            "JMP" | "JMP32" => Some(self.jump_name(code, instruction.src_reg)?),
            _ => None,
        };
        let Some(operation) = operation else {
            return Ok(None);
        };

        // Assemble the triple.
        let source = self.find_source(Field::SOURCE.extract(opcode))?;
        Ok(Some(format!("{operation}_{}_{}", source.name, class.name)))
    }

    /// The arithmetic operation a code selects, with the offset the row fixes
    /// fused where the table lists several.
    fn arithmetic_name(&self, code: u64, instruction: &Instruction) -> Result<Option<String>> {
        let Constraint::Fixed(offset) = instruction.offset else {
            bail!(
                "arithmetic opcode {:#04x} leaves its offset free",
                instruction.opcode
            );
        };
        let operation = self.find_operation(code, offset)?;

        // Arithmetic instructions `END` (endian, for byte swaps) are not handled.
        if operation.name == "END" {
            return Ok(None);
        }

        Ok(Some(if operation.offsets.len() > 1 {
            format!("{}{offset}", operation.name)
        } else {
            operation.name.clone()
        }))
    }

    /// The jump operation a code selects, with the source register the row
    /// fixes fused where the code's rows differ by it.
    fn jump_name(&self, code: u64, src_reg: Constraint) -> Result<String> {
        let jump = self.find_jump(code, src_reg)?;

        // Add the register where another row of the code pins a different one.
        let by_register = self
            .jumps
            .iter()
            .any(|other| u64::from(other.code) == code && other.src_reg != jump.src_reg);
        Ok(match src_reg {
            Constraint::Fixed(value) if by_register => format!("{}{value}", jump.name),
            Constraint::Fixed(_) | Constraint::Any => jump.name.clone(),
        })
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

    /// The jump operation a code selects for a source register.
    fn find_jump(&self, code: u64, src_reg: Constraint) -> Result<&JumpOp> {
        self.jumps
            .iter()
            .find(|op| {
                // A row admits any register, or pins one.
                u64::from(op.code) == code
                    && match op.src_reg {
                        bpf_rfc::spec::Constraint::Any => true,
                        bpf_rfc::spec::Constraint::Fixed(pinned) => {
                            src_reg == Constraint::Fixed(pinned)
                        }
                    }
            })
            .with_context(|| {
                format!("no jump operation has code {code:#x} and source register {src_reg:?}")
            })
    }
}
