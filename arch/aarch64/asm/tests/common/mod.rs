//! Shared helpers for the assembler's tests.

use aarch64_asm::Inst;
use aarch64_asm::types::{Gpr, GprSp, SimdFp};
use prim::U8Max;

/// A general-purpose register operand from a raw index.
pub(crate) fn gpr(index: u8) -> Gpr {
    Gpr {
        index: U8Max::new(index).expect("register index in range"),
    }
}

/// A stack-or-general register operand from a raw index.
pub(crate) fn gpr_sp(index: u8) -> GprSp {
    GprSp {
        index: U8Max::new(index).expect("register index in range"),
    }
}

/// A SIMD&FP register operand from a raw index.
pub(crate) fn simd_fp(index: u8) -> SimdFp {
    SimdFp {
        index: U8Max::new(index).expect("register index in range"),
    }
}

/// Print an instruction's assembly.
pub(crate) fn assembly_text(inst: Inst) -> String {
    inst.symbols().expect("instruction has symbols").to_string()
}
