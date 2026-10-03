//! Simulation of a BPF instruction by the AArch64 instructions it lowers to.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    crate::{
        execution::{Execution as BpfExecution, Outcome as BpfOutcome},
        lower::{embed_reg_num, spec_lower, spec_lower_add, spec_lower_mul},
        machine::{Machine as BpfMachine, is_alu_width, num_regs},
        semantics::execute as bpf_execute,
    },
    aarch64_asm::Inst as Aarch64Inst,
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, madd_64a_dp_3src::EncdecMadd64aDp3src,
    },
    aarch64_asm::operands::{EncdecAddAddsubShiftOp, EncdecGpr},
    aarch64_sem::{
        execution::{Execution as Aarch64Execution, Outcome as Aarch64Outcome},
        machine::Machine as Aarch64Machine,
        semantics::Semantics,
    },
    aslstd::bits::Bits,
    bidir::{SpecMapping, WellFormed},
    bpf_asm::{
        Inst as BpfInst,
        encodings::{add_x_alu64::EncdecAddXAlu64, mul_x_alu64::EncdecMulXAlu64},
        operands::EncdecReg,
        types::{AddXAlu64, MulXAlu64},
    },
    vstd::arithmetic::power2::lemma2_to64,
};

verus! {

/// Reports whether BPF and AArch64 machine states are matching.
///
/// This defines the simulation relation between BPF and AArch64 machine states.
/// Lowering embeds BPF state into AArch64 state, and this predicate checks that
/// the two states are equal on the embedding. It also requires that both
/// machine states are well formed, but otherwise asserts nothing outside of the
/// embedding.
pub open spec fn states_match(bpf: BpfMachine, aarch64: Aarch64Machine) -> bool {
    &&& bpf.wf()
    &&& aarch64.wf()
    &&& forall|n: nat|
        n < num_regs() ==> (#[trigger] bpf.regs[n as int]) == aarch64.r[embed_reg_num(n) as int]
}

/// Matched machines read the same value from a register.
proof fn lemma_matched_read<const W: u64>(bpf: BpfMachine, aarch64: Aarch64Machine, n: nat)
    requires
        states_match(bpf, aarch64),
        n < num_regs(),
        is_alu_width(W),
    ensures
        bpf.r::<W>(n) == aarch64.x::<W>(embed_reg_num(n)),
{
    assert(bpf.regs[n as int] == aarch64.r[embed_reg_num(n) as int]);
}

/// Writing one value to the same register of each leaves them matched.
proof fn lemma_matched_write<const W: u64>(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    n: nat,
    v: Bits<W>,
)
    requires
        states_match(bpf, aarch64),
        n < num_regs(),
        is_alu_width(W),
        v.wf(),
    ensures
        states_match(bpf.set_r::<W>(n, v), aarch64.set_x::<W>(embed_reg_num(n), v)),
{
    let post_bpf = bpf.set_r::<W>(n, v);
    let post_aarch64 = aarch64.set_x::<W>(embed_reg_num(n), v);
    bpf.lemma_set_r_wf::<W>(n, v);
    aarch64.lemma_set_x_wf::<W>(embed_reg_num(n), v);
    assert forall|m: nat| m < num_regs() implies (#[trigger] post_bpf.regs[m as int])
        == post_aarch64.r[embed_reg_num(m) as int] by {
        if m != n {
            assert(bpf.regs[m as int] == aarch64.r[embed_reg_num(m) as int]);
        }
    }
}

/// Reports whether a BPF execution and an AArch64 execution ended the same way.
pub open spec fn outcomes_match(bpf: BpfOutcome, aarch64: Aarch64Outcome) -> bool {
    match bpf {
        BpfOutcome::Retired => aarch64 is Retired,
    }
}

/// Reports whether a BPF execution and an AArch64 execution correspond.
pub open spec fn executions_match(bpf: BpfExecution, aarch64: Aarch64Execution) -> bool {
    &&& states_match(bpf.state, aarch64.state)
    &&& outcomes_match(bpf.outcome, aarch64.outcome)
}

/// The result of executing an AArch64 instruction the lowering emits.
pub open spec fn aarch64_execute(a: Aarch64Inst, state: Aarch64Machine) -> Option<
    Aarch64Execution,
> {
    match a {
        Aarch64Inst::Add64AddsubShift(x) => {
            match EncdecAdd64AddsubShift::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        Aarch64Inst::Madd64aDp3src(x) => {
            match EncdecMadd64aDp3src::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        _ => None,
    }
}

/// The result of executing AArch64 instructions in order.
///
/// Execution stops at the first instruction that does not retire.
pub open spec fn aarch64_run(insts: Seq<Aarch64Inst>, state: Aarch64Machine) -> Option<
    Aarch64Execution,
>
    decreases insts.len(),
{
    if insts.len() == 0 {
        Some(Aarch64Execution { state, outcome: Aarch64Outcome::Retired })
    } else {
        match aarch64_execute(insts[0], state) {
            Some(e) => if e.outcome is Retired {
                aarch64_run(insts.drop_first(), e.state)
            } else {
                Some(e)
            },
            None => None,
        }
    }
}

/// Running one instruction is executing it.
broadcast proof fn lemma_aarch64_run_one(a: Aarch64Inst, state: Aarch64Machine)
    ensures
        #[trigger] aarch64_run(seq![a], state) == aarch64_execute(a, state),
{
    assert(seq![a].drop_first() =~= Seq::<Aarch64Inst>::empty());
    reveal_with_fuel(aarch64_run, 2);
}

/// A BPF instruction and the AArch64 instructions it lowers to take matched
/// machines to matched machines.
pub proof fn step_simulation(bpf: BpfMachine, aarch64: Aarch64Machine, i: BpfInst)
    requires
        states_match(bpf, aarch64),
        i.wf(),
    ensures
        #![verifier::proof_note("simulation")]
        spec_lower(i) matches Some(lowered) ==> {
            &&& bpf_execute(i, bpf) matches Some(b)
            &&& aarch64_run(lowered, aarch64) matches Some(r)
            &&& executions_match(b, r)
        },
{
    broadcast use lemma_aarch64_run_one;

    reveal(<BpfInst as WellFormed>::wf);
    match i {
        BpfInst::AddXAlu64(x) => step_simulation_add(bpf, aarch64, x),
        BpfInst::MulXAlu64(x) => step_simulation_mul(bpf, aarch64, x),
        _ => {},
    }
}

/// The simulation for `{ADD, X, ALU64}`.
proof fn step_simulation_add(bpf: BpfMachine, aarch64: Aarch64Machine, x: AddXAlu64)
    requires
        states_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::AddXAlu64(x), bpf) matches Some(b) && aarch64_execute(
            spec_lower_add(x),
            aarch64,
        ) matches Some(r) && executions_match(b, r),
{
    broadcast use prim::group_umax_lemmas;

    reveal(<EncdecAddXAlu64 as SpecMapping>::spec_forward);
    reveal(<EncdecReg as SpecMapping>::spec_forward);
    reveal(<EncdecAdd64AddsubShift as SpecMapping>::spec_forward);
    reveal(<EncdecAddAddsubShiftOp as SpecMapping>::spec_forward);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let s = x.src.index@ as nat;

    // The shifted source operand is the register itself.
    aarch64.lemma_x_wf::<64>(embed_reg_num(s));
    aarch64.x::<64>(embed_reg_num(s)).lemma_lsl_zero();

    // Both sides read the same operands.
    lemma_matched_read::<64>(bpf, aarch64, d);
    lemma_matched_read::<64>(bpf, aarch64, s);

    // Both sides write the same value to the destination.
    let result = bpf.r::<64>(d).add(bpf.r::<64>(s));
    bpf.r::<64>(d).lemma_add_wf(bpf.r::<64>(s));
    lemma_matched_write::<64>(bpf, aarch64, d, result);
}

/// The simulation for `{MUL, X, ALU64}`.
proof fn step_simulation_mul(bpf: BpfMachine, aarch64: Aarch64Machine, x: MulXAlu64)
    requires
        states_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::MulXAlu64(x), bpf) matches Some(b) && aarch64_execute(
            spec_lower_mul(x),
            aarch64,
        ) matches Some(r) && executions_match(b, r),
{
    broadcast use prim::group_umax_lemmas;

    reveal(<EncdecMulXAlu64 as SpecMapping>::spec_forward);
    reveal(<EncdecReg as SpecMapping>::spec_forward);
    reveal(<EncdecMadd64aDp3src as SpecMapping>::spec_forward);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let s = x.src.index@ as nat;

    // Both sides read the same operands.
    lemma_matched_read::<64>(bpf, aarch64, d);
    lemma_matched_read::<64>(bpf, aarch64, s);

    // Both sides write the same value to the destination.
    let product = (bpf.r::<64>(d).uint() * bpf.r::<64>(s).uint()) as int;
    let result = Bits::<64>::trunc(product);
    Bits::<64>::lemma_trunc_wf(product);
    lemma_matched_write::<64>(bpf, aarch64, d, result);
}

} // verus!
