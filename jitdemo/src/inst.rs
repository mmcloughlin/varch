//! Representation and execution of a BPF instruction.
use vstd::prelude::*;

use bidir::WellFormed;

#[cfg(verus_keep_ghost)]
use aarch64_sem::bits::Bits;

#[cfg(verus_keep_ghost)]
use crate::{
    execution::Execution,
    machine::{Machine, num_regs},
    semantics::{ADD_X_ALU64, MUL_X_ALU64},
};

verus! {

/// A register operand.
#[derive(Debug)]
pub struct Reg {
    pub num: u8,
}

impl WellFormed for Reg {
    open spec fn wf(self) -> bool {
        self.num < num_regs()
    }
}

/// `{ADD, X, ALU64}`, 64-bit addition with a register source.
#[derive(Debug)]
pub struct AddXAlu64 {
    pub dst: Reg,
    pub src: Reg,
}

impl WellFormed for AddXAlu64 {
    open spec fn wf(self) -> bool {
        &&& self.dst.wf()
        &&& self.src.wf()
    }
}

/// `{MUL, X, ALU64}`, 64-bit multiplication with a register source.
#[derive(Debug)]
pub struct MulXAlu64 {
    pub dst: Reg,
    pub src: Reg,
}

impl WellFormed for MulXAlu64 {
    open spec fn wf(self) -> bool {
        &&& self.dst.wf()
        &&& self.src.wf()
    }
}

/// A BPF instruction.
#[derive(Debug)]
pub enum Inst {
    AddXAlu64(AddXAlu64),
    MulXAlu64(MulXAlu64),
}

impl WellFormed for Inst {
    open spec fn wf(self) -> bool {
        match self {
            Inst::AddXAlu64(i) => i.wf(),
            Inst::MulXAlu64(i) => i.wf(),
        }
    }
}

/// The value a register operand puts in its encoding field.
///
/// RFC 9669 Section 3.1 gives both `src_reg` and `dst_reg` four bits.
pub open spec fn encode_reg(r: Reg) -> Bits<4> {
    Bits::<4>::new(r.num as nat)
}

/// Execute a single instruction starting from a given state.
///
/// Returns the execution result, including the output state.
pub open spec fn execute(i: Inst, state: Machine) -> Execution {
    match i {
        Inst::AddXAlu64(x) => ADD_X_ALU64(state, encode_reg(x.src), encode_reg(x.dst)),
        Inst::MulXAlu64(x) => MUL_X_ALU64(state, encode_reg(x.src), encode_reg(x.dst)),
    }
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use vstd::arithmetic::power2::lemma2_to64;
    use super::*;

    /// A four-bit field holds every register the machine has.
    proof fn test_reg_encodes(r: Reg)
        requires
            r.wf(),
    {
        lemma2_to64();
        assert(encode_reg(r).wf());
        assert(encode_reg(r).uint() == r.num);
    }

}

} // verus!
