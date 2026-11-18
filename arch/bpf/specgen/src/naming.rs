//! Determine BPF instruction names from registry and RFC tables.
//!
//! The standards do not explicitly name instructions. RFC 9669 Section 4.1
//! writes one as a triple, "{ADD, X, ALU}, where 'code' = ADD, 'source' = X,
//! and 'class' = ALU". In the common case, an entry's name is that triple with
//! the braces and commas turned into underscores: `ADD_X_ALU`. Section 5.1
//! writes a load or store the same way, `{MEM, <size>, STX}`, so `MEM_W_STX`.
//! Where instructions share a triple, the value that tells them apart is fused
//! to the operation: the offset in `MOVSX8_X_ALU64`, the source register in
//! `CALL1_K_JMP` and `IMM2_DW_LD`. An atomic operation takes the name its
//! immediate selects: `ATOMIC_FETCH_ADD_W_STX`.

use anyhow::{Context as _, Result, bail};
use bpf_iana::spec::{Constraint, Instruction};
use bpf_notation::{BinOp, Expr};
use bpf_rfc::spec::{
    ArithmeticOp, ByteSwap, Class, ComplexAtomicOp, Document, JumpOp, Mode, SimpleAtomicOp, Size,
    Source,
};

use crate::layout::{self, Field};

/// The name of Table 5's byte swap operation, `END`.
const BYTE_SWAP_OPERATION: &str = "END";

/// The name of Table 11's modifier row, "return old value".
const FETCH_MODIFIER: &str = "FETCH";

/// The tables naming what an instruction's opcode and fields select.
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
    /// Table 6, "Byte Swap Instructions".
    ///
    /// ```text
    /// +=======+==========+=======+===========================+
    /// | class | source   | Value | Description               |
    /// +=======+==========+=======+===========================+
    /// | ALU   | LE       | 0     | convert between host byte |
    /// |       |          |       | order and little endian   |
    /// +-------+----------+-------+---------------------------+
    /// | ALU   | BE       | 1     | convert between host byte |
    /// |       |          |       | order and big endian      |
    /// +-------+----------+-------+---------------------------+
    /// | ALU64 | Reserved | 0     | do byte swap              |
    /// |       |          |       | unconditionally           |
    /// +-------+----------+-------+---------------------------+
    /// ```
    ///
    /// The source bit of a byte swap selects a byte order from this table
    /// rather than an operand from Table 4.
    byte_swaps: Vec<ByteSwap>,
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
    /// Table 8, "Mode Modifier".
    ///
    /// ```text
    /// +========+=======+===============================+=============+
    /// | mode   | Value | Description                   | Reference   |
    /// +========+=======+===============================+=============+
    ///   ...
    /// +--------+-------+-------------------------------+-------------+
    /// | MEM    | 3     | regular load and store        | Section 5.1 |
    /// |        |       | operations                    |             |
    /// +--------+-------+-------------------------------+-------------+
    ///   ...
    /// ```
    modes: Vec<Mode>,
    /// Table 9, "Size Modifier".
    ///
    /// ```text
    /// +======+=======+=======================+
    /// | size | Value | Description           |
    /// +======+=======+=======================+
    /// | W    | 0     | word (4 bytes)        |
    /// +------+-------+-----------------------+
    ///   ...
    /// ```
    sizes: Vec<Size>,
    /// Table 10, "Simple Atomic Operations".
    ///
    /// ```text
    /// +=====+=======+=============+
    /// | imm | Value | Description |
    /// +=====+=======+=============+
    /// | ADD | 0x00  | atomic add  |
    /// +-----+-------+-------------+
    ///   ...
    /// +-----+-------+-------------+
    /// | XOR | 0xa0  | atomic xor  |
    /// +-----+-------+-------------+
    /// ```
    simple_atomics: Vec<SimpleAtomicOp>,
    /// Table 11, "Complex Atomic Operations and a Modifier".
    ///
    /// ```text
    /// +=========+==============+=============================+
    /// | imm     | Value        | Description                 |
    /// +=========+==============+=============================+
    /// | FETCH   | 0x01         | modifier: return old value  |
    /// +---------+--------------+-----------------------------+
    /// | XCHG    | 0xe0 | FETCH | atomic exchange             |
    /// +---------+--------------+-----------------------------+
    /// | CMPXCHG | 0xf0 | FETCH | atomic compare and exchange |
    /// +---------+--------------+-----------------------------+
    /// ```
    complex_atomics: Vec<ComplexAtomicOp>,
}

impl Tables {
    /// Read the tables from the RFC.
    pub fn from_document(document: &Document) -> Result<Tables> {
        Ok(Tables {
            classes: document.classes()?,
            sources: document.sources()?,
            arithmetic: document.arithmetic()?,
            byte_swaps: document.byte_swaps()?,
            jumps: document.jumps()?,
            modes: document.modes()?,
            sizes: document.sizes()?,
            simple_atomics: document.simple_atomics()?,
            complex_atomics: document.complex_atomics()?,
        })
    }

    /// Derive the name of an instruction from the tables.
    pub fn encoding_name(&self, instruction: &Instruction) -> Result<String> {
        // Name each part of the opcode, most significant first, by the RFC's
        // table for it.
        let class = self.class_of(instruction)?;
        let mut names = Vec::new();
        for part in layout::opcode_parts(&class.name)? {
            names.push(self.part_name(&class.name, part, instruction)?);
        }
        Ok(names.join("_"))
    }

    /// The class an instruction's opcode selects.
    pub fn class_of(&self, instruction: &Instruction) -> Result<&Class> {
        self.find_class(Field::CLASS.extract(u64::from(instruction.opcode)))
    }

    /// The opcode of a load or store, from the RFC's names for its mode, size
    /// and class.
    pub fn load_store_opcode(&self, mode: &str, size: &str, class: &str) -> Result<u8> {
        let class = self.find_class_named(class)?;
        if layout::opcode_parts(&class.name)? != [Field::MODE, Field::SIZE, Field::CLASS] {
            bail!("class {} is not a load or store", class.name);
        }
        let opcode = Field::MODE.place(u64::from(self.find_mode_named(mode)?.value))?
            | Field::SIZE.place(u64::from(self.find_size_named(size)?.value))?
            | Field::CLASS.place(u64::from(class.value))?;
        Ok(u8::try_from(opcode)?)
    }

    /// The RFC's name for the value an instruction's opcode gives a part.
    fn part_name(&self, class: &str, part: &Field, instruction: &Instruction) -> Result<String> {
        let value = part.extract(u64::from(instruction.opcode));
        Ok(match *part {
            Field::CODE if matches!(class, "JMP" | "JMP32") => {
                self.jump_name(value, instruction.src_reg)?
            }
            Field::CODE => self.arithmetic_name(value, instruction)?,
            Field::SOURCE if self.swaps_bytes(class, instruction) => {
                self.byte_order_name(class, value)?
            }
            Field::MODE => self.mode_name(value, instruction)?,
            _ => {
                let Some(name) = self.field_value_name(part, value)? else {
                    bail!("no table for the {} part", part.name);
                };
                name.to_string()
            }
        })
    }

    /// The arithmetic operation a code selects, with the offset the row fixes
    /// fused where the table lists several.
    fn arithmetic_name(&self, code: u64, instruction: &Instruction) -> Result<String> {
        let Constraint::Fixed(offset) = instruction.offset else {
            bail!(
                "arithmetic opcode {:#04x} leaves its offset free",
                instruction.opcode
            );
        };
        let operation = self.find_operation(code, offset)?;

        // Section 4.2: "The 'imm' field encodes the width of the swap
        // operations."
        if operation.name == BYTE_SWAP_OPERATION {
            let Constraint::Fixed(width) = instruction.imm else {
                bail!(
                    "byte swap {:#04x} leaves its width free",
                    instruction.opcode
                );
            };
            return Ok(format!("{}{width}", operation.name));
        }

        Ok(if operation.offsets.len() > 1 {
            format!("{}{offset}", operation.name)
        } else {
            operation.name.clone()
        })
    }

    /// Reports whether an instruction is a byte swap, whose source bit
    /// selects a byte order rather than an operand.
    fn swaps_bytes(&self, class: &str, instruction: &Instruction) -> bool {
        // Table 6 lists the classes with byte swaps.
        if !self.byte_swaps.iter().any(|swap| swap.class == class) {
            return false;
        }
        let code = Field::CODE.extract(u64::from(instruction.opcode));
        self.arithmetic
            .iter()
            .any(|op| op.name == BYTE_SWAP_OPERATION && u64::from(op.code) == code)
    }

    /// The byte order a byte swap's source bit selects, from Table 6.
    ///
    /// The 64-bit class's row reads `Reserved`, the bit being unused there,
    /// and Section 4.2 writes that swap `{END, TO, ALU64}`.
    fn byte_order_name(&self, class: &str, value: u64) -> Result<String> {
        let swap = self
            .byte_swaps
            .iter()
            .find(|swap| swap.class == class && u64::from(swap.value) == value)
            .with_context(|| format!("no byte order for class {class} at source {value}"))?;
        if swap.source == "Reserved" {
            return Ok("TO".to_string());
        }
        Ok(swap.source.clone())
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

    /// The name of a load or store mode, with the value that tells apart
    /// instructions sharing its triple.
    fn mode_name(&self, value: u64, instruction: &Instruction) -> Result<String> {
        let mode = self.find_mode(value)?;

        // Section 5.3: "The 'imm' field is used to encode the actual atomic
        // operation."
        if mode.name == "ATOMIC" {
            let Constraint::Fixed(imm) = instruction.imm else {
                bail!(
                    "atomic {:#04x} leaves its operation free",
                    instruction.opcode
                );
            };
            return Ok(format!("{}_{}", mode.name, self.atomic_name(imm)?));
        }

        // Section 5.4: "The following table defines a set of {IMM, DW, LD}
        // instructions with opcode subtypes in the 'src_reg' field".
        if mode.name == "IMM" && self.size_of(instruction)?.name == "DW" {
            let Constraint::Fixed(subtype) = instruction.src_reg else {
                bail!(
                    "wide load {:#04x} leaves its subtype free",
                    instruction.opcode
                );
            };
            return Ok(format!("{}{subtype}", mode.name));
        }

        Ok(mode.name.clone())
    }

    /// The atomic operation an immediate selects, from Tables 10 and 11.
    ///
    /// Section 5.3: "The FETCH modifier is optional for simple atomic
    /// operations and is always set for the complex atomic operations." A
    /// simple operation with the modifier takes it first, as the registry's
    /// `atomic_fetch_add_32` does.
    fn atomic_name(&self, imm: u32) -> Result<String> {
        // A complex operation, whose value includes the modifier.
        for op in &self.complex_atomics {
            if op.name != FETCH_MODIFIER && self.complex_atomic_value(op)? == imm {
                return Ok(op.name.clone());
            }
        }

        // A simple operation, with or without the modifier.
        let fetch = self.complex_atomic_value(self.find_complex_atomic(FETCH_MODIFIER)?)?;
        let op = self.find_simple_atomic(imm & !fetch)?;
        if imm & fetch == 0 {
            return Ok(op.name.clone());
        }
        Ok(format!("{FETCH_MODIFIER}_{}", op.name))
    }

    /// The immediate a row of Table 11 gives.
    fn complex_atomic_value(&self, op: &ComplexAtomicOp) -> Result<u32> {
        self.atomic_expr_value(&op.value)
    }

    /// The value of an expression in Table 11's value column.
    ///
    /// A name stands for the value of the row it names.
    fn atomic_expr_value(&self, expr: &Expr) -> Result<u32> {
        match expr {
            Expr::Lit(lit) => Ok(u32::try_from(lit.value)?),
            Expr::Ident(name) => self.complex_atomic_value(self.find_complex_atomic(name)?),
            Expr::Binary(binary) if binary.op == BinOp::Or => Ok(self
                .atomic_expr_value(&binary.left)?
                | self.atomic_expr_value(&binary.right)?),
            // No other expression appears in the table.
            _ => bail!("unsupported atomic value {expr}"),
        }
    }

    /// The access size an instruction's opcode selects.
    fn size_of(&self, instruction: &Instruction) -> Result<&Size> {
        self.find_size(Field::SIZE.extract(u64::from(instruction.opcode)))
    }

    /// The RFC's name for a value of the field, where it gives one.
    pub fn field_value_name(&self, field: &Field, value: u64) -> Result<Option<&str>> {
        Ok(match *field {
            Field::CLASS => Some(self.find_class(value)?.name.as_str()),
            Field::SOURCE => Some(self.find_source(value)?.name.as_str()),
            Field::MODE => Some(self.find_mode(value)?.name.as_str()),
            Field::SIZE => Some(self.find_size(value)?.name.as_str()),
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

    /// The class with the given name.
    fn find_class_named(&self, name: &str) -> Result<&Class> {
        self.classes
            .iter()
            .find(|class| class.name == name)
            .with_context(|| format!("no class {name}"))
    }

    /// The source the opcode's source bit selects.
    fn find_source(&self, value: u64) -> Result<&Source> {
        self.sources
            .iter()
            .find(|source| u64::from(source.value) == value)
            .with_context(|| format!("source {value} selects nothing"))
    }

    /// The mode the opcode's mode part selects.
    fn find_mode(&self, value: u64) -> Result<&Mode> {
        self.modes
            .iter()
            .find(|mode| u64::from(mode.value) == value)
            .with_context(|| format!("mode {value} selects nothing"))
    }

    /// The mode with the given name.
    fn find_mode_named(&self, name: &str) -> Result<&Mode> {
        self.modes
            .iter()
            .find(|mode| mode.name == name)
            .with_context(|| format!("no mode {name}"))
    }

    /// The access size the opcode's size part selects.
    fn find_size(&self, value: u64) -> Result<&Size> {
        self.sizes
            .iter()
            .find(|size| u64::from(size.value) == value)
            .with_context(|| format!("size {value} selects nothing"))
    }

    /// The access size with the given name.
    fn find_size_named(&self, name: &str) -> Result<&Size> {
        self.sizes
            .iter()
            .find(|size| size.name == name)
            .with_context(|| format!("no size {name}"))
    }

    /// The simple atomic operation an immediate selects.
    fn find_simple_atomic(&self, value: u32) -> Result<&SimpleAtomicOp> {
        self.simple_atomics
            .iter()
            .find(|op| u32::from(op.value) == value)
            .with_context(|| format!("atomic immediate {value:#04x} selects nothing"))
    }

    /// The row of the complex atomic operations table with the given name.
    fn find_complex_atomic(&self, name: &str) -> Result<&ComplexAtomicOp> {
        self.complex_atomics
            .iter()
            .find(|op| op.name == name)
            .with_context(|| format!("no atomic operation {name}"))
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
