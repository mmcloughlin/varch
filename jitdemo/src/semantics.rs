//! BPF instruction semantics: how an instruction acts on virtual machine state.
// Lint relaxations for ghost code only the Verus build sees.
#![cfg_attr(
    verus_keep_ghost,
    expect(
        non_snake_case,
        reason = "names from the standard do not match Rust conventions"
    )
)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    aslstd::bits::Bits,
    bidir::SpecMapping,
    bpf_asm::{
        Inst,
        encodings::{
            add_x_alu64::EncdecAddXAlu64, mov_k_alu64::EncdecMovKAlu64,
            mul_x_alu64::EncdecMulXAlu64,
        },
    },
};

#[cfg(verus_keep_ghost)]
use crate::{
    execution::{Execution, Outcome},
    machine::Machine,
};

verus! {

/// The result of executing an instruction on `state`.
///
/// Nothing for an instruction outside the covered subset.
pub open spec fn execute(i: Inst, state: Machine) -> Option<Execution> {
    match i {
        Inst::AddXAlu64(x) => {
            match EncdecAddXAlu64::spec_forward(x) {
                Some(e) => Some(
                    ADD_X_ALU64(
                        state,
                        Bits::<4>::new(e.src_reg@ as nat),
                        Bits::<4>::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MulXAlu64(x) => {
            match EncdecMulXAlu64::spec_forward(x) {
                Some(e) => Some(
                    MUL_X_ALU64(
                        state,
                        Bits::<4>::new(e.src_reg@ as nat),
                        Bits::<4>::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MovKAlu64(x) => {
            match EncdecMovKAlu64::spec_forward(x) {
                Some(e) => Some(
                    MOV_K_ALU64(
                        state,
                        Bits::<32>::new(e.imm@ as nat),
                        Bits::<4>::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        _ => None,
    }
}

/// `{ADD, X, ALU64}`, 64-bit addition with a register source.
///
/// RFC 9669 Section 4.1: "dst = dst + src", with "Underflow and overflow are
/// allowed during arithmetic operations, meaning the 64-bit or 32-bit value
/// will wrap".
pub open spec fn ADD_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r::<64>(dst_reg.uint());
    let src = state.r::<64>(src_reg.uint());
    let result = dst.add(src);
    Execution { state: state.set_r::<64>(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{MUL, X, ALU64}`, 64-bit multiplication with a register source.
///
/// RFC 9669 Section 4.1 gives no worked example, so the operation is its
/// arithmetic table's "dst *= src" and the prose's "Underflow and overflow are
/// allowed during arithmetic operations, meaning the 64-bit or 32-bit value
/// will wrap".
pub open spec fn MUL_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r::<64>(dst_reg.uint());
    let src = state.r::<64>(src_reg.uint());
    let result = Bits::<64>::trunc((dst.uint() * src.uint()) as int);
    Execution { state: state.set_r::<64>(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{MOV, K, ALU64}`, 64-bit move of an immediate.
///
/// RFC 9669 Section 4.1: "dst = (s64)imm".
pub open spec fn MOV_K_ALU64(state: Machine, imm: Bits<32>, dst_reg: Bits<4>) -> Execution {
    let result = imm.sign_extend::<64>();
    Execution { state: state.set_r::<64>(dst_reg.uint(), result), outcome: Outcome::Retired }
}

} // verus!
#[cfg(verus_keep_ghost)]
mod spec_tests {
    use vstd::arithmetic::power2::lemma2_to64;

    use super::*;
    use crate::machine::num_regs;

    /// Test that an instruction takes values `dst` and `src` to `want`.
    macro_rules! alu64_case {
        ( $name:ident : $op:ident ( $dst:expr, $src:expr ) == $want:expr ) => {
            verus! {
                proof fn $name(state: Machine, src_reg: nat, dst_reg: nat)
                    requires
                        state.wf(),
                        src_reg < num_regs(),
                        dst_reg < num_regs(),
                        src_reg != dst_reg,
                {
                    lemma2_to64();
                    let state = state.set_r::<64>(dst_reg, Bits::<64>::new($dst));
                    let state = state.set_r::<64>(src_reg, Bits::<64>::new($src));
                    // The registers the semantics reads are the ones written above.
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    assert(Bits::<4>::new(src_reg).uint() == src_reg);
                    // What those registers hold.
                    assert(state.r::<64>(dst_reg).uint() == $dst);
                    assert(state.r::<64>(src_reg).uint() == $src);
                    // The instruction, and what it leaves in the destination.
                    let exec = $op(state, Bits::<4>::new(src_reg), Bits::<4>::new(dst_reg));
                    assert(exec.state.r::<64>(dst_reg).uint() == $want);
                }
            }
        };
    }

    alu64_case!(test_add: ADD_X_ALU64(3, 4) == 7);
    alu64_case!(test_add_wraps: ADD_X_ALU64(0xffff_ffff_ffff_ffff, 2) == 1);
    alu64_case!(test_mul: MUL_X_ALU64(3, 4) == 12);
    alu64_case!(test_mul_wraps: MUL_X_ALU64(0x1_0000_0000, 0x1_0000_0002) == 0x2_0000_0000);

    /// Test that an instruction takes immediate `imm` to `want`.
    macro_rules! alu64_imm_case {
        ( $name:ident : $op:ident ( $imm:expr ) == $want:expr ) => {
            verus! {
                proof fn $name(state: Machine, dst_reg: nat)
                    requires
                        state.wf(),
                        dst_reg < num_regs(),
                {
                    lemma2_to64();
                    // The register the semantics writes is the one named.
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    // The instruction, and what it leaves in the destination.
                    let exec = $op(state, Bits::<32>::new($imm), Bits::<4>::new(dst_reg));
                    assert(exec.state.r::<64>(dst_reg).uint() == $want);
                }
            }
        };
    }

    alu64_imm_case!(test_mov: MOV_K_ALU64(0x4000_0001) == 0x4000_0001);
    alu64_imm_case!(test_mov_sign_extends: MOV_K_ALU64(0xffff_fff6) == 0xffff_ffff_ffff_fff6);
}
