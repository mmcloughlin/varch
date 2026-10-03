//! Compiling a BPF program to AArch64 machine code.
use vstd::prelude::*;

use alloc::vec::Vec;
use bpf_asm::Inst as BpfInst;

use crate::lower::lower;

#[cfg(verus_keep_ghost)]
use {crate::lower::spec_lower, aarch64_asm::Inst as Aarch64Inst};

verus! {

/// The AArch64 instruction words a BPF instruction compiles to.
///
/// Nothing where the instruction does not lower, or where what it lowers to
/// does not encode. [`compile_inst`] computes this.
pub open spec fn spec_compile_inst(i: BpfInst) -> Option<Seq<u32>> {
    match spec_lower(i) {
        Some(lowered) => if lowered.all(|a: Aarch64Inst| a.spec_encode() is Some) {
            Some(lowered.map_values(|a: Aarch64Inst| a.spec_encode()->0))
        } else {
            None
        },
        None => None,
    }
}

/// Compile a single instruction to AArch64 instruction words.
///
/// Returns nothing where the instruction does not lower, or where what it
/// lowers to does not encode.
pub fn compile_inst(i: &BpfInst) -> (r: Option<Vec<u32>>)
    ensures
        r.deep_view() == spec_compile_inst(*i),
{
    let lowered = lower(i)?;
    let mut words: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < lowered.len()
        invariant
            spec_lower(*i) == Some(lowered@),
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

/// The words a program compiles to, each instruction's in order.
///
/// Nothing where any instruction does not compile. [`compile`] computes this.
pub open spec fn spec_compile(program: Seq<BpfInst>) -> Option<Seq<u32>> {
    if program.all(|i: BpfInst| spec_compile_inst(i) is Some) {
        Some(program.flat_map(|i: BpfInst| spec_compile_inst(i)->0))
    } else {
        None
    }
}

/// Compile a program to the words its instructions compile to.
///
/// Each instruction's words follow the words of the one before it. Returns
/// nothing where any instruction does not compile.
pub fn compile(program: &[BpfInst]) -> (r: Option<Vec<u32>>)
    ensures
        r.deep_view() == spec_compile(program@),
{
    let mut words: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < program.len()
        invariant
            0 <= k <= program@.len(),
            program@.take(k as int).all(|i: BpfInst| spec_compile_inst(i) is Some),
            words@ == program@.take(k as int).flat_map(|i: BpfInst| spec_compile_inst(i)->0),
        decreases program.len() - k,
    {
        let Some(mut compiled) = compile_inst(&program[k]) else {
            // The instruction that does not compile is the witness `all` needs.
            let ghost compiles = |i: BpfInst| spec_compile_inst(i) is Some;
            assert(!compiles(program@[k as int]));
            return None;
        };
        proof {
            assert(compiled.deep_view() =~= compiled@);
            program@.lemma_flat_map_take_append(|i: BpfInst| spec_compile_inst(i)->0, k as int);
        }
        words.append(&mut compiled);
        k += 1;
    }
    proof {
        program@.lemma_take_len();
    }
    Some(words)
}

} // verus!
