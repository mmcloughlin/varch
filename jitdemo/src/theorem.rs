//! The statement of the per-instruction simulation theorem.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    crate::{
        aarch64::aarch64_run,
        execution::{Execution as BpfExecution, Outcome as BpfOutcome},
        layout::Layout,
        lower::spec_lower,
        machine::{Machine as BpfMachine, num_regs},
        semantics::step as bpf_step,
    },
    aarch64_asm::types::Gpr,
    aarch64_sem::{execution::Execution as Aarch64Execution, machine::Machine as Aarch64Machine},
    bpf_asm::Inst as BpfInst,
};

verus! {

/// The AArch64 register number a BPF register number is embedded in.
///
/// BPF has fewer registers than the target, so we can use a fixed assignment.
/// The AAPCS64 calling convention makes x0 through x10 caller-saved, so leaf
/// functions are free to use them.
pub open spec fn embed_reg_num(n: nat) -> nat {
    n
}

/// Reports whether BPF and AArch64 registers and memory match.
///
/// Lowering embeds BPF state into AArch64 state: each BPF register in an
/// AArch64 register, and BPF memory as AArch64 memory at the same addresses.
/// This predicate checks that the two states are equal on the embedding. It
/// also requires that both machine states are well formed, but otherwise
/// asserts nothing outside of the embedding.
pub open spec fn data_match(bpf: BpfMachine, aarch64: Aarch64Machine) -> bool {
    &&& bpf.wf()
    &&& aarch64.wf()
    &&& forall|n: nat|
        n < num_regs() ==> (#[trigger] bpf.regs[n as int]) == aarch64.r[embed_reg_num(n) as int]
    &&& bpf.memory == aarch64.memory
}

/// Reports whether BPF and AArch64 machine states match under `layout`.
///
/// This defines the simulation relation between BPF and AArch64 machine
/// states: their registers and memory match, and the AArch64 program counter
/// is at the compiled code of the instruction at the BPF program counter.
pub open spec fn states_match(bpf: BpfMachine, aarch64: Aarch64Machine, layout: Layout) -> bool {
    &&& data_match(bpf, aarch64)
    &&& layout.contains(bpf.pc)
    &&& aarch64.pc == layout.address(bpf.pc)
}

/// Reports whether a BPF execution and an AArch64 execution correspond under
/// `layout`.
pub open spec fn executions_match(
    bpf: BpfExecution,
    aarch64: Aarch64Execution,
    layout: Layout,
) -> bool {
    &&& aarch64.outcome is Retired
    &&& match bpf.outcome {
        BpfOutcome::Retired => states_match(bpf.state, aarch64.state, layout),
        // At program exit the AArch64 program counter is at the return address
        // in the link register.
        BpfOutcome::Exited => {
            &&& data_match(bpf.state, aarch64.state)
            &&& aarch64.state.pc == aarch64.state.x::<64>(Gpr::spec_lr().index@ as nat)
        },
    }
}

/// Reports whether running `i`'s compiled code from `aarch64` simulates
/// stepping `i` from `bpf`.
///
/// Where `i` lowers, and spans as many words in `layout` as it lowers to, both
/// run and their executions match under `layout`.
pub open spec fn step_simulates(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    i: BpfInst,
    layout: Layout,
) -> bool {
    spec_lower(i, layout.starts, bpf.pc) matches Some(block) ==> layout.inst_spans(
        bpf.pc,
        block.len(),
    ) ==> {
        &&& bpf_step(i, bpf) matches Some(b)
        &&& aarch64_run(block, aarch64) matches Some(r)
        &&& executions_match(b, r, layout)
    }
}

} // verus!
