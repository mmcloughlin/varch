//! Compiling a BPF program to AArch64 machine code.
use vstd::prelude::*;

use alloc::vec::Vec;

use crate::inst::Inst;
use crate::lower::lower;

#[cfg(verus_keep_ghost)]
use crate::lower::spec_lower;

verus! {

/// The AArch64 instruction word a BPF instruction compiles to.
///
/// Nothing where the instruction does not lower, or where what it lowers to
/// does not encode. [`compile_inst`] computes this.
pub open spec fn spec_compile_inst(i: Inst) -> Option<u32> {
    match spec_lower(i) {
        Some(a) => a.spec_encode(),
        None => None,
    }
}

/// Compile a single instruction to an AArch64 instruction word.
///
/// Returns nothing where the instruction does not lower, or where what it
/// lowers to does not encode.
pub fn compile_inst(i: &Inst) -> Option<u32>
    returns
        spec_compile_inst(*i),
{
    lower(i)?.encode()
}

/// Compile a program to the words its instructions compile to.
///
/// The correspondence is instruction by instruction: the word at each index is
/// what the instruction at that index compiles to. Returns nothing where any
/// instruction does not compile.
pub fn compile(program: &[Inst]) -> (r: Option<Vec<u32>>)
    ensures
        #![verifier::proof_note("compiles exactly when every instruction does")]
        r is Some <==> forall|k: int|
            0 <= k < program@.len() ==> (#[trigger] spec_compile_inst(program@[k])) is Some,
        #![verifier::proof_note("each word is what its instruction compiles to")]
        r matches Some(ws) ==> {
            &&& ws@.len() == program@.len()
            &&& forall|k: int|
                0 <= k < program@.len() ==> (#[trigger] spec_compile_inst(program@[k])) == Some(
                    ws@[k],
                )
        },
{
    let mut words: Vec<u32> = Vec::new();
    let mut k = 0;
    while k < program.len()
        invariant
            0 <= k <= program@.len(),
            words@.len() == k,
            forall|j: int|
                0 <= j < k ==> (#[trigger] spec_compile_inst(program@[j])) == Some(words@[j]),
        decreases program.len() - k,
    {
        let w = compile_inst(&program[k])?;
        words.push(w);
        k += 1;
    }
    Some(words)
}

} // verus!
