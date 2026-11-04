//! Compiling a BPF program to AArch64 machine code.
use vstd::prelude::*;

use alloc::{vec, vec::Vec};
use bpf_asm::Inst as BpfInst;

use crate::lower::lower;

#[cfg(verus_keep_ghost)]
use {crate::lower::spec_lower, aarch64_asm::Inst as Aarch64Inst};

verus! {

/// A BPF program's compiled code.
#[derive(Debug, PartialEq, Eq)]
pub struct Code {
    /// The words, each one AArch64 instruction.
    pub words: Vec<u32>,
    /// The compiled code layout: where each instruction's code starts, in words.
    ///
    /// The entry after the last instruction's is where the code ends.
    pub starts: Vec<usize>,
}

/// The words the BPF instruction `i` at `pc` compiles to.
///
/// The compiled code layout is given by `starts`. Entry `k` is where
/// instruction `k`'s compiled code starts, in words. Returns `None` where the
/// instruction does not lower, or where what it lowers to does not encode.
pub open spec fn spec_compile_inst(i: BpfInst, starts: Seq<usize>, pc: int) -> Option<Seq<u32>> {
    match spec_lower(i, starts, pc) {
        Some(lowered) => if lowered.all(|a: Aarch64Inst| a.spec_encode() is Some) {
            Some(lowered.map_values(|a: Aarch64Inst| a.spec_encode()->0))
        } else {
            None
        },
        None => None,
    }
}

/// Compile the BPF instruction `i` at `pc` to AArch64 instruction words.
///
/// The compiled code layout is given by `starts`. Entry `k` is where
/// instruction `k`'s compiled code starts, in words. Returns `None` where the
/// instruction does not lower, or where what it lowers to does not encode.
fn compile_inst(i: &BpfInst, starts: &[usize], pc: usize) -> (r: Option<Vec<u32>>)
    ensures
        r.deep_view() == spec_compile_inst(*i, starts@, pc as int),
{
    let lowered = lower(i, starts, pc)?;
    let mut words: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < lowered.len()
        invariant
            spec_lower(*i, starts@, pc as int) == Some(lowered@),
            0 <= k <= lowered@.len(),
            words@.len() == k,
            forall|j: int| 0 <= j < k ==> (#[trigger] lowered@[j].spec_encode()) == Some(words@[j]),
        decreases lowered.len() - k,
    {
        let Some(w) = lowered[k].encode() else {
            // The instruction that does not encode is the witness `all` needs.
            let ghost encodes = |a: Aarch64Inst| a.spec_encode() is Some;
            assert(!encodes(lowered@[k as int]));
            return None;
        };
        words.push(w);
        k += 1;
    }
    assert(words@ =~= lowered@.map_values(|a: Aarch64Inst| a.spec_encode()->0));
    Some(words)
}

/// The words `program` compiles to.
///
/// Each instruction's words follow those of the one before it. The compiled
/// code layout is given by `starts`. Entry `k` is where instruction `k`'s
/// compiled code starts, in words. Returns `None` where any instruction does
/// not compile.
pub open spec fn spec_compile(program: Seq<BpfInst>, starts: Seq<usize>) -> Option<Seq<u32>>
    decreases program.len(),
{
    if program.len() == 0 {
        Some(seq![])
    } else {
        let k = program.len() - 1;
        match spec_compile(program.drop_last(), starts) {
            Some(words) => match spec_compile_inst(program[k], starts, k) {
                Some(code) => Some(words + code),
                None => None,
            },
            None => None,
        }
    }
}

/// Compile a program to AArch64 code.
///
/// The instructions are compiled against the layout in [`Code::starts`]. That
/// each instruction's code starts at its entry is assumed rather than
/// verified. Returns `None` where an instruction does not compile, or where
/// the code is longer than a `usize` can count.
pub fn compile(program: &[BpfInst]) -> (r: Option<Code>)
    ensures
        r matches Some(code) ==> spec_compile(program@, code.starts@) == Some(code.words@),
{
    // Place each instruction's code.
    //
    // Each instruction is sized by lowering it against the table as it's being
    // populated. The table is initially filled with zeros.
    let mut starts: Vec<usize> = vec![0; program.len()];
    starts.push(0);
    let mut k = 0;
    while k < program.len()
        invariant
            starts@.len() == program@.len() + 1,
            0 <= k <= program@.len(),
        decreases program.len() - k,
    {
        let block = lower(&program[k], starts.as_slice(), k)?;
        starts[k + 1] = starts[k].checked_add(block.len())?;
        k += 1;
    }

    // Emit each instruction's code against the whole table.
    let mut words: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < program.len()
        invariant
            0 <= k <= program@.len(),
            spec_compile(program@.take(k as int), starts@) == Some(words@),
        decreases program.len() - k,
    {
        let mut block = compile_inst(&program[k], starts.as_slice(), k)?;
        proof {
            assert(block.deep_view() =~= block@);
            assert(program@.take(k + 1).drop_last() =~= program@.take(k as int));
        }
        words.append(&mut block);
        k += 1;
    }
    proof {
        program@.lemma_take_len();
    }
    Some(Code { words, starts })
}

} // verus!
