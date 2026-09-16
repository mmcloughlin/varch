//! Where each field of a basic instruction sits in the word.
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
//! The figures are bytes in order, and the multi-byte fields and the two
//! register nibbles are read in the host's byte order, so the positions
//! below are the figures read as one 64-bit word on a little-endian host.
//! They are hand-written: a wrong one is wrong for every entry at once, and
//! no proof downstream catches it.

/// A field of the instruction word.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Field {
    /// The name RFC 9669 gives it.
    pub name: &'static str,
    /// Position of the least significant bit.
    pub lsb: u8,
    pub width: u8,
}

impl Field {
    const fn new(name: &'static str, lsb: u8, width: u8) -> Field {
        Field { name, lsb, width }
    }

    /// The field's bits, in the low bits of the result.
    pub fn extract(self, word: u64) -> u64 {
        (word >> self.lsb) & self.mask()
    }

    /// The field's bits, in the low bits.
    pub fn mask(self) -> u64 {
        // A right shift, since a left shift by the word width overflows.
        u64::MAX >> (64 - u32::from(self.width))
    }

    /// The field's bits, where they sit in the word.
    pub fn placed_mask(self) -> u64 {
        self.mask() << self.lsb
    }
}

/// Bits in an instruction word.
pub const WORD_WIDTH: u8 = 64;

// The fields of a basic instruction, most significant first.
pub const IMM: Field = Field::new("imm", 32, 32);
pub const OFFSET: Field = Field::new("offset", 16, 16);
pub const SRC_REG: Field = Field::new("src_reg", 12, 4);
pub const DST_REG: Field = Field::new("dst_reg", 8, 4);
pub const OPCODE: Field = Field::new("opcode", 0, 8);
pub const FIELDS: &[Field] = &[IMM, OFFSET, SRC_REG, DST_REG, OPCODE];

// The parts of an arithmetic or jump opcode, most significant first.
pub const CODE: Field = Field::new("code", 4, 4);
pub const SOURCE: Field = Field::new("source", 3, 1);
pub const CLASS: Field = Field::new("class", 0, 3);
pub const OPCODE_PARTS: &[Field] = &[CODE, SOURCE, CLASS];

/// The largest register number a field may name.
///
/// Section 3.1 gives each register field as a "register number (0-10)".
pub const MAX_REGISTER: u32 = 10;

#[cfg(test)]
mod tests {
    use super::{DST_REG, FIELDS, Field, IMM, OFFSET, OPCODE, OPCODE_PARTS, SRC_REG};

    // The example Section 3.1 gives for a little-endian host: bytes
    // 07 01 00 00 44 33 22 11 for `r1 += 0x11223344`.
    #[test]
    fn test_reads_document_example() {
        let word = u64::from_le_bytes([0x07, 0x01, 0x00, 0x00, 0x44, 0x33, 0x22, 0x11]);
        assert_eq!(OPCODE.extract(word), 0x07);
        assert_eq!(DST_REG.extract(word), 1);
        assert_eq!(SRC_REG.extract(word), 0);
        assert_eq!(OFFSET.extract(word), 0);
        assert_eq!(IMM.extract(word), 0x1122_3344);
    }

    /// The bits the fields cover, each covered once.
    fn covered(fields: &[Field]) -> u64 {
        let mut covered = 0u64;
        for field in fields {
            assert_eq!(covered & field.placed_mask(), 0, "{}", field.name);
            covered |= field.placed_mask();
        }
        covered
    }

    #[test]
    fn test_fields_partition_word() {
        assert_eq!(covered(FIELDS), u64::MAX);
    }

    #[test]
    fn test_parts_partition_opcode() {
        assert_eq!(covered(OPCODE_PARTS), OPCODE.placed_mask());
    }
}
