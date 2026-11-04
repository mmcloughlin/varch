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
            add_x_alu64::EncdecAddXAlu64, exit_k_jmp::EncdecExitKJmp, ja_k_jmp::EncdecJaKJmp,
            mem_b_ldx::EncdecMemBLdx, mem_b_st::EncdecMemBSt, mem_b_stx::EncdecMemBStx,
            mem_dw_ldx::EncdecMemDwLdx, mem_dw_st::EncdecMemDwSt, mem_dw_stx::EncdecMemDwStx,
            mem_h_ldx::EncdecMemHLdx, mem_h_st::EncdecMemHSt, mem_h_stx::EncdecMemHStx,
            mem_w_ldx::EncdecMemWLdx, mem_w_st::EncdecMemWSt, mem_w_stx::EncdecMemWStx,
            mov_k_alu64::EncdecMovKAlu64, mul_x_alu64::EncdecMulXAlu64,
        },
    },
};

#[cfg(verus_keep_ghost)]
use crate::{
    execution::{Execution, Outcome},
    machine::Machine,
};

verus! {

/// The size of a memory access, as an opcode's size modifier gives it.
///
/// RFC 9669 Section 5, Table 9: `W` is a "word (4 bytes)", `H` a "half word (2
/// bytes)", `B` a "byte" and `DW` a "double word (8 bytes)".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessSize {
    W,
    H,
    B,
    DW,
}

/// The result of executing an instruction on `state`.
///
/// Nothing for an instruction outside the covered subset.
pub open spec fn execute(i: Inst, state: Machine) -> Option<Execution> {
    match i {
        Inst::AddXAlu64(x) => {
            match EncdecAddXAlu64::spec_forward(x) {
                Some(e) => Some(
                    ADD_X_ALU64(state, Bits::new(e.src_reg@ as nat), Bits::new(e.dst_reg@ as nat)),
                ),
                None => None,
            }
        },
        Inst::MulXAlu64(x) => {
            match EncdecMulXAlu64::spec_forward(x) {
                Some(e) => Some(
                    MUL_X_ALU64(state, Bits::new(e.src_reg@ as nat), Bits::new(e.dst_reg@ as nat)),
                ),
                None => None,
            }
        },
        Inst::MovKAlu64(x) => {
            match EncdecMovKAlu64::spec_forward(x) {
                Some(e) => Some(
                    MOV_K_ALU64(state, Bits::new(e.imm@ as nat), Bits::new(e.dst_reg@ as nat)),
                ),
                None => None,
            }
        },
        Inst::JaKJmp(x) => {
            match EncdecJaKJmp::spec_forward(x) {
                Some(e) => Some(JA_K_JMP(state, Bits::new(e.offset@ as nat))),
                None => None,
            }
        },
        Inst::ExitKJmp(x) => {
            match EncdecExitKJmp::spec_forward(x) {
                Some(_) => Some(EXIT_K_JMP(state)),
                None => None,
            }
        },
        Inst::MemBLdx(x) => {
            match EncdecMemBLdx::spec_forward(x) {
                Some(e) => Some(
                    MEM_B_LDX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemBStx(x) => {
            match EncdecMemBStx::spec_forward(x) {
                Some(e) => Some(
                    MEM_B_STX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemBSt(x) => {
            match EncdecMemBSt::spec_forward(x) {
                Some(e) => Some(
                    MEM_B_ST(
                        state,
                        Bits::new(e.imm@ as nat),
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemHLdx(x) => {
            match EncdecMemHLdx::spec_forward(x) {
                Some(e) => Some(
                    MEM_H_LDX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemHStx(x) => {
            match EncdecMemHStx::spec_forward(x) {
                Some(e) => Some(
                    MEM_H_STX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemHSt(x) => {
            match EncdecMemHSt::spec_forward(x) {
                Some(e) => Some(
                    MEM_H_ST(
                        state,
                        Bits::new(e.imm@ as nat),
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemWLdx(x) => {
            match EncdecMemWLdx::spec_forward(x) {
                Some(e) => Some(
                    MEM_W_LDX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemWStx(x) => {
            match EncdecMemWStx::spec_forward(x) {
                Some(e) => Some(
                    MEM_W_STX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemWSt(x) => {
            match EncdecMemWSt::spec_forward(x) {
                Some(e) => Some(
                    MEM_W_ST(
                        state,
                        Bits::new(e.imm@ as nat),
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemDwLdx(x) => {
            match EncdecMemDwLdx::spec_forward(x) {
                Some(e) => Some(
                    MEM_DW_LDX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemDwStx(x) => {
            match EncdecMemDwStx::spec_forward(x) {
                Some(e) => Some(
                    MEM_DW_STX(
                        state,
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.src_reg@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        Inst::MemDwSt(x) => {
            match EncdecMemDwSt::spec_forward(x) {
                Some(e) => Some(
                    MEM_DW_ST(
                        state,
                        Bits::new(e.imm@ as nat),
                        Bits::new(e.offset@ as nat),
                        Bits::new(e.dst_reg@ as nat),
                    ),
                ),
                None => None,
            }
        },
        _ => None,
    }
}

/// The result of stepping `i` from `state`.
///
/// The counter moves past `i`, then `i` executes. RFC 9669 Section 4.3 counts
/// a jump's offset "relative to the instruction following the jump
/// instruction", so a jump adds its offset to the moved counter.
pub open spec fn step(i: Inst, state: Machine) -> Option<Execution> {
    execute(i, Machine { pc: state.pc + 1, ..state })
}

/// `{ADD, X, ALU64}`, 64-bit addition with a register source.
///
/// RFC 9669 Section 4.1: "dst = dst + src", with "Underflow and overflow are
/// allowed during arithmetic operations, meaning the 64-bit or 32-bit value
/// will wrap".
#[verifier::opaque]
pub open spec fn ADD_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r(dst_reg.uint());
    let src = state.r(src_reg.uint());
    let result = dst.add(src);
    Execution { state: state.set_r(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{MUL, X, ALU64}`, 64-bit multiplication with a register source.
///
/// RFC 9669 Section 4.1 gives no worked example, so the operation is its
/// arithmetic table's "dst *= src" and the prose's "Underflow and overflow are
/// allowed during arithmetic operations, meaning the 64-bit or 32-bit value
/// will wrap".
#[verifier::opaque]
pub open spec fn MUL_X_ALU64(state: Machine, src_reg: Bits<4>, dst_reg: Bits<4>) -> Execution {
    let dst = state.r(dst_reg.uint());
    let src = state.r(src_reg.uint());
    let result = Bits::<64>::trunc((dst.uint() * src.uint()) as int);
    Execution { state: state.set_r(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{MOV, K, ALU64}`, 64-bit move of an immediate.
///
/// RFC 9669 Section 4.1: "dst = (s64)imm".
#[verifier::opaque]
pub open spec fn MOV_K_ALU64(state: Machine, imm: Bits<32>, dst_reg: Bits<4>) -> Execution {
    let result = imm.sign_extend::<64>();
    Execution { state: state.set_r(dst_reg.uint(), result), outcome: Outcome::Retired }
}

/// `{JA, K, JMP}`, a jump by the offset.
///
/// RFC 9669 Section 4.3, Table 7: "PC += offset", where "the offset to
/// increment by is in units of 64-bit instructions relative to the instruction
/// following the jump instruction".
#[verifier::opaque]
pub open spec fn JA_K_JMP(state: Machine, offset: Bits<16>) -> Execution {
    Execution {
        state: Machine { pc: state.pc + offset.sint(), ..state },
        outcome: Outcome::Retired,
    }
}

/// `{EXIT, K, JMP}`, a return from the program.
///
/// RFC 9669 Section 4.3, Table 7: "return".
#[verifier::opaque]
pub open spec fn EXIT_K_JMP(state: Machine) -> Execution {
    Execution { state, outcome: Outcome::Exited }
}

/// The address a load or store accesses: register `base_reg` plus `offset`.
///
/// RFC 9669 Section 3.1 gives the offset as a "signed integer offset used with
/// pointer arithmetic", so it is sign extended to the register's width.
pub open spec fn effective_address(state: Machine, base_reg: Bits<4>, offset: Bits<16>) -> Bits<
    64,
> {
    state.r(base_reg.uint()).add(offset.sign_extend::<64>())
}

/// A load of `size` into a register.
///
/// RFC 9669 Section 5.1: "dst = *(unsigned size *) (src + offset)", where
/// "'unsigned size' is one of: u8, u16, u32, or u64".
pub open spec fn ldx(
    state: Machine,
    size: AccessSize,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    let address = effective_address(state, src_reg, offset);
    let value = match size {
        AccessSize::W => state.mem::<32>(address).zero_extend::<64>(),
        AccessSize::H => state.mem::<16>(address).zero_extend::<64>(),
        AccessSize::B => state.mem::<8>(address).zero_extend::<64>(),
        AccessSize::DW => state.mem::<64>(address),
    };
    Execution { state: state.set_r(dst_reg.uint(), value), outcome: Outcome::Retired }
}

/// `{MEM, B, LDX}`, 8-bit load into a register.
#[verifier::opaque]
pub open spec fn MEM_B_LDX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    ldx(state, AccessSize::B, offset, src_reg, dst_reg)
}

/// `{MEM, H, LDX}`, 16-bit load into a register.
#[verifier::opaque]
pub open spec fn MEM_H_LDX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    ldx(state, AccessSize::H, offset, src_reg, dst_reg)
}

/// `{MEM, W, LDX}`, 32-bit load into a register.
#[verifier::opaque]
pub open spec fn MEM_W_LDX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    ldx(state, AccessSize::W, offset, src_reg, dst_reg)
}

/// `{MEM, DW, LDX}`, 64-bit load into a register.
#[verifier::opaque]
pub open spec fn MEM_DW_LDX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    ldx(state, AccessSize::DW, offset, src_reg, dst_reg)
}

/// A store of `size` of `value`'s low bits.
#[verifier::opaque]
pub open spec fn store_value(
    state: Machine,
    size: AccessSize,
    value: Bits<64>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    let address = effective_address(state, dst_reg, offset);
    let state = match size {
        AccessSize::W => state.set_mem::<32>(address, value.slice::<0, 32>()),
        AccessSize::H => state.set_mem::<16>(address, value.slice::<0, 16>()),
        AccessSize::B => state.set_mem::<8>(address, value.slice::<0, 8>()),
        AccessSize::DW => state.set_mem::<64>(address, value),
    };
    Execution { state, outcome: Outcome::Retired }
}

/// A store of `size` from a register.
///
/// RFC 9669 Section 5.1: "*(size *) (dst + offset) = src".
pub open spec fn stx(
    state: Machine,
    size: AccessSize,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    store_value(state, size, state.r(src_reg.uint()), offset, dst_reg)
}

/// A store of `size` from an immediate.
///
/// RFC 9669 Section 5.1: "*(size *) (dst + offset) = imm", where Section 3.1
/// gives `imm` as a "signed integer immediate value", so it is sign extended
/// to the register's width.
#[verifier::opaque]
pub open spec fn st(
    state: Machine,
    size: AccessSize,
    imm: Bits<32>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    store_value(state, size, imm.sign_extend::<64>(), offset, dst_reg)
}

/// `{MEM, B, STX}`, 8-bit store from a register.
#[verifier::opaque]
pub open spec fn MEM_B_STX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    stx(state, AccessSize::B, offset, src_reg, dst_reg)
}

/// `{MEM, H, STX}`, 16-bit store from a register.
#[verifier::opaque]
pub open spec fn MEM_H_STX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    stx(state, AccessSize::H, offset, src_reg, dst_reg)
}

/// `{MEM, W, STX}`, 32-bit store from a register.
#[verifier::opaque]
pub open spec fn MEM_W_STX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    stx(state, AccessSize::W, offset, src_reg, dst_reg)
}

/// `{MEM, DW, STX}`, 64-bit store from a register.
#[verifier::opaque]
pub open spec fn MEM_DW_STX(
    state: Machine,
    offset: Bits<16>,
    src_reg: Bits<4>,
    dst_reg: Bits<4>,
) -> Execution {
    stx(state, AccessSize::DW, offset, src_reg, dst_reg)
}

/// `{MEM, B, ST}`, 8-bit store of an immediate.
#[verifier::opaque]
pub open spec fn MEM_B_ST(
    state: Machine,
    imm: Bits<32>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    st(state, AccessSize::B, imm, offset, dst_reg)
}

/// `{MEM, H, ST}`, 16-bit store of an immediate.
#[verifier::opaque]
pub open spec fn MEM_H_ST(
    state: Machine,
    imm: Bits<32>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    st(state, AccessSize::H, imm, offset, dst_reg)
}

/// `{MEM, W, ST}`, 32-bit store of an immediate.
#[verifier::opaque]
pub open spec fn MEM_W_ST(
    state: Machine,
    imm: Bits<32>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    st(state, AccessSize::W, imm, offset, dst_reg)
}

/// `{MEM, DW, ST}`, 64-bit store of an immediate.
#[verifier::opaque]
pub open spec fn MEM_DW_ST(
    state: Machine,
    imm: Bits<32>,
    offset: Bits<16>,
    dst_reg: Bits<4>,
) -> Execution {
    st(state, AccessSize::DW, imm, offset, dst_reg)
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
                    reveal($op);
                    lemma2_to64();
                    let state = state.set_r(dst_reg, Bits::<64>::new($dst));
                    let state = state.set_r(src_reg, Bits::<64>::new($src));
                    // The registers the semantics reads are the ones written above.
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    assert(Bits::<4>::new(src_reg).uint() == src_reg);
                    // What those registers hold.
                    assert(state.r(dst_reg).uint() == $dst);
                    assert(state.r(src_reg).uint() == $src);
                    // The instruction, and what it leaves in the destination.
                    let exec = $op(state, Bits::<4>::new(src_reg), Bits::<4>::new(dst_reg));
                    assert(exec.state.r(dst_reg).uint() == $want);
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
                    reveal($op);
                    lemma2_to64();
                    // The register the semantics writes is the one named.
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    // The immediate sign extended, as native casts compute it.
                    Bits::<32>::new($imm).lemma_sign_extend_u32_u64();
                    assert($imm as u32 as i32 as u64 == $want as u64) by (bit_vector);
                    // The instruction, and what it leaves in the destination.
                    let exec = $op(state, Bits::<32>::new($imm), Bits::<4>::new(dst_reg));
                    assert(exec.state.r(dst_reg).uint() == $want);
                }
            }
        };
    }

    alu64_imm_case!(test_mov: MOV_K_ALU64(0x4000_0001) == 0x4000_0001);
    alu64_imm_case!(test_mov_sign_extends: MOV_K_ALU64(0xffff_fff6) == 0xffff_ffff_ffff_fff6);

    /// Test that a load reads memory into the destination.
    macro_rules! load_case {
        (
            $name:ident : $op:ident(src = $base:expr, offset = $offset:expr)
                == mem::<$w:literal>($address:expr)
        ) => {
            verus! {
                proof fn $name(state: Machine, src_reg: nat, dst_reg: nat)
                    requires
                        state.wf(),
                        src_reg < num_regs(),
                        dst_reg < num_regs(),
                {
                    reveal($op);
                    lemma2_to64();
                    let state = state.set_r(src_reg, Bits::<64>::new($base));
                    // The registers the semantics names are the ones given.
                    assert(Bits::<4>::new(src_reg).uint() == src_reg);
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    // The address is the base plus the offset as a signed integer.
                    let offset = Bits::<16>::new($offset);
                    Bits::<64>::new($base).lemma_add_sign_extend(offset);
                    Bits::<64>::new($base).lemma_add_int_in_range(offset.sint());
                    // The instruction, and what it leaves in the destination.
                    let exec = $op(state, offset, Bits::<4>::new(src_reg), Bits::<4>::new(dst_reg));
                    let read = state.mem::<$w>(Bits::<64>::new($address));
                    assert(exec.state.r(dst_reg).uint() == read.uint());
                }
            }
        };
    }

    load_case!(test_ldxb: MEM_B_LDX(src = 0x1000, offset = 0xffff) == mem::<8>(0xfff));
    load_case!(test_ldxh: MEM_H_LDX(src = 0x1000, offset = 0xffff) == mem::<16>(0xfff));
    load_case!(test_ldxw: MEM_W_LDX(src = 0x1000, offset = 0xffff) == mem::<32>(0xfff));
    load_case!(test_ldxdw: MEM_DW_LDX(src = 0x1000, offset = 0xffff) == mem::<64>(0xfff));
    load_case!(test_ldxw_positive_offset: MEM_W_LDX(src = 0x1000, offset = 0x100) == mem::<32>(0x1100));

    /// Test that a store writes the source to memory.
    macro_rules! store_case {
        (
            $name:ident : $op:ident(dst = $base:expr, offset = $offset:expr, src = $value:expr)
                == set_mem::<$w:literal>($address:expr, $want:expr)
        ) => {
            verus! {
                proof fn $name(state: Machine, src_reg: nat, dst_reg: nat)
                    requires
                        state.wf(),
                        src_reg < num_regs(),
                        dst_reg < num_regs(),
                        src_reg != dst_reg,
                {
                    reveal($op);
                    reveal(store_value);
                    lemma2_to64();
                    let state = state.set_r(dst_reg, Bits::<64>::new($base));
                    let state = state.set_r(src_reg, Bits::<64>::new($value));
                    // The registers the semantics names are the ones written above.
                    assert(Bits::<4>::new(src_reg).uint() == src_reg);
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    // The address is the base plus the offset as a signed integer.
                    let offset = Bits::<16>::new($offset);
                    Bits::<64>::new($base).lemma_add_sign_extend(offset);
                    Bits::<64>::new($base).lemma_add_int_in_range(offset.sint());
                    // The instruction, and the one write it makes.
                    let exec = $op(state, offset, Bits::<4>::new(src_reg), Bits::<4>::new(dst_reg));
                    let write = Bits::<$w>::new($want);
                    assert(state.r(src_reg).slice::<0, $w>() == write);
                    assert(exec.state == state.set_mem::<$w>(Bits::<64>::new($address), write));
                }
            }
        };
    }

    store_case!(test_stxb: MEM_B_STX(dst = 0x1000, offset = 0xffff, src = 0x1234_5678_9abc_def0)
        == set_mem::<8>(0xfff, 0xf0));
    store_case!(test_stxh: MEM_H_STX(dst = 0x1000, offset = 0xffff, src = 0x1234_5678_9abc_def0)
        == set_mem::<16>(0xfff, 0xdef0));
    store_case!(test_stxw: MEM_W_STX(dst = 0x1000, offset = 0xffff, src = 0x1234_5678_9abc_def0)
        == set_mem::<32>(0xfff, 0x9abc_def0));
    store_case!(test_stxdw: MEM_DW_STX(dst = 0x1000, offset = 0xffff, src = 0x1234_5678_9abc_def0)
        == set_mem::<64>(0xfff, 0x1234_5678_9abc_def0));
    store_case!(test_stxw_positive_offset: MEM_W_STX(dst = 0x1000, offset = 0x100, src = 0x1234_5678_9abc_def0)
        == set_mem::<32>(0x1100, 0x9abc_def0));

    /// Test that a store of an immediate writes it sign extended to memory.
    macro_rules! store_imm_case {
        (
            $name:ident : $op:ident(
                dst = $base:expr, offset = $offset:expr, imm = $imm:expr, extended = $extended:expr
            ) == set_mem::<$w:literal>($address:expr, $want:expr)
        ) => {
            verus! {
                proof fn $name(state: Machine, dst_reg: nat)
                    requires
                        state.wf(),
                        dst_reg < num_regs(),
                {
                    reveal($op);
                    reveal(st);
                    reveal(store_value);
                    lemma2_to64();
                    let state = state.set_r(dst_reg, Bits::<64>::new($base));
                    // The register the semantics names is the one written above.
                    assert(Bits::<4>::new(dst_reg).uint() == dst_reg);
                    // The address is the base plus the offset as a signed integer.
                    let offset = Bits::<16>::new($offset);
                    Bits::<64>::new($base).lemma_add_sign_extend(offset);
                    Bits::<64>::new($base).lemma_add_int_in_range(offset.sint());
                    // The immediate sign extended, as native casts compute it.
                    let imm = Bits::<32>::new($imm);
                    imm.lemma_sign_extend_u32_u64();
                    assert($imm as u32 as i32 as u64 == $extended as u64) by (bit_vector);
                    // The instruction, and the one write it makes.
                    let exec = $op(state, imm, offset, Bits::<4>::new(dst_reg));
                    let write = Bits::<$w>::new($want);
                    assert(Bits::<64>::new($extended).slice::<0, $w>() == write);
                    assert(exec.state == state.set_mem::<$w>(Bits::<64>::new($address), write));
                }
            }
        };
    }

    store_imm_case!(test_stb: MEM_B_ST(dst = 0x1000, offset = 0xffff, imm = 0x8765_4321,
        extended = 0xffff_ffff_8765_4321) == set_mem::<8>(0xfff, 0x21));
    store_imm_case!(test_sth: MEM_H_ST(dst = 0x1000, offset = 0xffff, imm = 0x8765_4321,
        extended = 0xffff_ffff_8765_4321) == set_mem::<16>(0xfff, 0x4321));
    store_imm_case!(test_stw: MEM_W_ST(dst = 0x1000, offset = 0xffff, imm = 0x8765_4321,
        extended = 0xffff_ffff_8765_4321) == set_mem::<32>(0xfff, 0x8765_4321));
    store_imm_case!(test_stdw: MEM_DW_ST(dst = 0x1000, offset = 0xffff, imm = 0x8765_4321,
        extended = 0xffff_ffff_8765_4321) == set_mem::<64>(0xfff, 0xffff_ffff_8765_4321));
}
