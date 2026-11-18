//! Field layout for BPF instruction encoding.
//!
//! RFC 9669 Section 3.1 draws a basic instruction as
//!
//! ```text
//! +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
//! |    opcode     |     regs      |            offset             |
//! +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
//! |                              imm                              |
//! +-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
//! ```
//!
//! with the register byte "encoded as follows on a little-endian host":
//!
//! ```text
//! +-+-+-+-+-+-+-+-+
//! |src_reg|dst_reg|
//! +-+-+-+-+-+-+-+-+
//! ```
//!
//! and Section 4 divides the opcode of an arithmetic or jump instruction as
//!
//! ```text
//! +-+-+-+-+-+-+-+-+
//! |  code |s|class|
//! +-+-+-+-+-+-+-+-+
//! ```
//!
//! and Section 5 divides that of a load or store as
//!
//! ```text
//! +-+-+-+-+-+-+-+-+
//! |mode |sz |class|
//! +-+-+-+-+-+-+-+-+
//! ```
//!
//! The figures are in byte order, and the multi-byte fields and the two
//! register nibbles are read in the host's byte order. Positions defined in
//! this module are these figures read as a 64-bit word on a little-endian host.

use anyhow::{Result, bail};

/// A field of the instruction encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The name RFC 9669 gives it.
    pub name: &'static str,
    /// Position of the least significant bit.
    pub lsb: u8,
    /// The width of the field in bits.
    pub width: u8,
    pub kind: FieldKind,
}

/// What a field holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// A register index.
    Register,
    /// A value taken as it is.
    Value,
    /// A signed integer, in two's complement.
    Signed,
}

impl Field {
    // The fields of a basic instruction, most significant first.
    //
    // RFC 9669 Section 3.1: "offset: signed integer offset used with pointer
    // arithmetic, except where otherwise specified (some arithmetic
    // instructions reuse this field for other purposes)". The rows that reuse
    // it fix its value, so an operand is always the signed offset.
    pub const IMM: Field = Field::new("imm", 32, 32, FieldKind::Value);
    pub const OFFSET: Field = Field::new("offset", 16, 16, FieldKind::Signed);
    pub const SRC_REG: Field = Field::new("src_reg", 12, 4, FieldKind::Register);
    pub const DST_REG: Field = Field::new("dst_reg", 8, 4, FieldKind::Register);
    pub const OPCODE: Field = Field::new("opcode", 0, 8, FieldKind::Value);

    // The parts of an opcode, which a class divides one of two ways.
    pub const CODE: Field = Field::new("code", 4, 4, FieldKind::Value);
    pub const SOURCE: Field = Field::new("source", 3, 1, FieldKind::Value);
    pub const MODE: Field = Field::new("mode", 5, 3, FieldKind::Value);
    pub const SIZE: Field = Field::new("size", 3, 2, FieldKind::Value);
    pub const CLASS: Field = Field::new("class", 0, 3, FieldKind::Value);

    const fn new(name: &'static str, lsb: u8, width: u8, kind: FieldKind) -> Field {
        Field {
            name,
            lsb,
            width,
            kind,
        }
    }

    /// The field's value in a word.
    pub fn extract(self, word: u64) -> u64 {
        (word >> self.lsb) & self.mask()
    }

    /// A word holding the value at the field's bits.
    pub fn place(self, value: u64) -> Result<u64> {
        if value > self.mask() {
            bail!("{} {value} is wider than {} bits", self.name, self.width);
        }
        Ok(value << self.lsb)
    }

    /// A mask of the field's width.
    pub fn mask(self) -> u64 {
        // A right shift, since a left shift by the word width overflows.
        u64::MAX >> (64 - u32::from(self.width))
    }

    /// A mask of the field's bits in the word.
    pub fn placed_mask(self) -> u64 {
        self.mask() << self.lsb
    }
}

/// The parts a class divides its opcode into, most significant first.
///
/// RFC 9669 Section 4: "For arithmetic and jump instructions (ALU, ALU64,
/// JMP, and JMP32), the 8-bit 'opcode' field is divided into three parts".
/// Section 5: "For load and store instructions (LD, LDX, ST, and STX), the
/// 8-bit 'opcode' field is divided as follows".
pub fn opcode_parts(class: &str) -> Result<&'static [Field]> {
    Ok(match class {
        "ALU" | "ALU64" | "JMP" | "JMP32" => &[Field::CODE, Field::SOURCE, Field::CLASS],
        "LD" | "LDX" | "ST" | "STX" => &[Field::MODE, Field::SIZE, Field::CLASS],
        _ => bail!("no opcode division for class {class}"),
    })
}

/// Bits in an instruction word.
pub const WORD_WIDTH: u8 = 64;

/// The largest register index.
///
/// Section 3.1 gives each register field as a "register number (0-10)".
pub const MAX_REGISTER: u32 = 10;

#[cfg(test)]
mod tests {
    use super::Field;

    // The example Section 3.1 gives for a little-endian host: bytes
    // 07 01 00 00 44 33 22 11 for `r1 += 0x11223344`.
    #[test]
    fn test_reads_document_example() {
        let word = u64::from_le_bytes([0x07, 0x01, 0x00, 0x00, 0x44, 0x33, 0x22, 0x11]);
        assert_eq!(Field::OPCODE.extract(word), 0x07);
        assert_eq!(Field::DST_REG.extract(word), 1);
        assert_eq!(Field::SRC_REG.extract(word), 0);
        assert_eq!(Field::OFFSET.extract(word), 0);
        assert_eq!(Field::IMM.extract(word), 0x1122_3344);
    }

    #[test]
    fn test_place_inverts_extract() {
        let word = Field::SIZE.place(3).unwrap();
        assert_eq!(word, 0x18);
        assert_eq!(Field::SIZE.extract(word), 3);
    }

    #[test]
    fn test_rejects_wide_value() {
        assert!(Field::SIZE.place(4).is_err());
    }

    /// The bits the fields cover.
    ///
    /// Fails where two fields share a bit.
    fn covered_bits(fields: &[Field]) -> u64 {
        let mut covered = 0u64;
        for field in fields {
            assert_eq!(covered & field.placed_mask(), 0, "{}", field.name);
            covered |= field.placed_mask();
        }
        covered
    }

    #[test]
    fn test_fields_partition_word() {
        let fields = [
            Field::IMM,
            Field::OFFSET,
            Field::SRC_REG,
            Field::DST_REG,
            Field::OPCODE,
        ];
        assert_eq!(covered_bits(&fields), u64::MAX);
    }
}
