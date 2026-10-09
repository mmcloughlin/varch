//! Simulation of a BPF instruction by the AArch64 instructions it lowers to.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    crate::{
        aarch64::{
            aarch64_run, aarch64_runs_straight_to, aarch64_step, lemma_aarch64_run_append,
            lemma_aarch64_run_one,
        },
        execution::{Execution as BpfExecution, Outcome as BpfOutcome},
        lower::{
            embed_reg, embed_reg_num, spec_lower, spec_lower_add, spec_lower_mul,
            spec_materialize_const,
        },
        machine::{Machine as BpfMachine, is_alu_width, num_regs},
        semantics::execute as bpf_execute,
    },
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, madd_64a_dp_3src::EncdecMadd64aDp3src,
        movk_64_movewide::EncdecMovk64Movewide, movn_64_movewide::EncdecMovn64Movewide,
        movz_64_movewide::EncdecMovz64Movewide,
    },
    aarch64_asm::operands::{EncdecAddAddsubShiftOp, EncdecGpr},
    aarch64_asm::types::Gpr,
    aarch64_sem::{
        execution::{Execution as Aarch64Execution, Outcome as Aarch64Outcome},
        machine::{Machine as Aarch64Machine, num_gprs},
        properties,
        step::{fall_through, lemma_fall_through_by_compose},
    },
    aslstd::bits::Bits,
    bidir::{SpecMapping, WellFormed},
    bpf_asm::{
        Inst as BpfInst,
        encodings::{
            add_x_alu64::EncdecAddXAlu64, mov_k_alu64::EncdecMovKAlu64,
            mul_x_alu64::EncdecMulXAlu64,
        },
        operands::EncdecReg,
        types::{AddXAlu64, MovKAlu64, MulXAlu64},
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
    reveal(<BpfInst as WellFormed>::wf);
    match i {
        BpfInst::AddXAlu64(x) => {
            step_simulation_add(bpf, aarch64, x);
            lemma_aarch64_run_one(spec_lower_add(x), aarch64);
        },
        BpfInst::MulXAlu64(x) => {
            step_simulation_mul(bpf, aarch64, x);
            lemma_aarch64_run_one(spec_lower_mul(x), aarch64);
        },
        BpfInst::MovKAlu64(x) => step_simulation_mov(bpf, aarch64, x),
        _ => {},
    }
}

/// The simulation for `{ADD, X, ALU64}`.
proof fn step_simulation_add(bpf: BpfMachine, aarch64: Aarch64Machine, x: AddXAlu64)
    requires
        states_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::AddXAlu64(x), bpf) matches Some(b) && aarch64_step(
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
        bpf_execute(BpfInst::MulXAlu64(x), bpf) matches Some(b) && aarch64_step(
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

/// The simulation for `{MOV, K, ALU64}`.
proof fn step_simulation_mov(bpf: BpfMachine, aarch64: Aarch64Machine, x: MovKAlu64)
    requires
        states_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::MovKAlu64(x), bpf) matches Some(b) && aarch64_run(
            spec_materialize_const(embed_reg(x.dst), x.imm@),
            aarch64,
        ) matches Some(r) && executions_match(b, r),
{
    broadcast use prim::group_umax_lemmas;

    reveal(<EncdecMovKAlu64 as SpecMapping>::spec_forward);
    reveal(<EncdecReg as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let n = x.imm@;

    // Both sides sign extend the immediate the same way.
    Bits::<32>::new(n as nat).lemma_sign_extend_u32_u64();

    // The AArch64 side materializes the immediate in the destination.
    lemma_materialize_const(embed_reg(x.dst), n, aarch64);

    // Both sides write the same value to the destination.
    lemma_matched_write::<64>(bpf, aarch64, d, Bits::<64>::new(spec_sign_extend_32(n) as nat));
}

/// A 32-bit immediate sign extended to 64 bits.
spec fn spec_sign_extend_32(n: u32) -> u64 {
    n as i32 as u64
}

/// Running the instructions that materialize a 32-bit constant is equivalent to
/// writing the sign-extended value to `xd`.
proof fn lemma_materialize_const(xd: Gpr, n: u32, state: Aarch64Machine)
    requires
        xd.wf(),
        state.wf(),
    ensures
        aarch64_runs_straight_to(
            spec_materialize_const(xd, n),
            state,
            state.set_x(xd.index@ as nat, Bits::<64>::new(spec_sign_extend_32(n) as nat)),
        ),
{
    broadcast use prim::group_umax_lemmas, prim::group_affine_lemmas;

    lemma2_to64();
    let d = xd.index@ as nat;
    let rd = Bits::<5>::new(d);
    let v = spec_sign_extend_32(n);
    let lo = (n & 0xffff) as u16;
    let hi = (n >> 16u32) as u16;

    // Read the instructions as the encodings they map to.
    let insts = spec_materialize_const(xd, n);
    reveal(<EncdecMovz64Movewide as SpecMapping>::spec_forward);
    reveal(<EncdecMovn64Movewide as SpecMapping>::spec_forward);
    reveal(<EncdecMovk64Movewide as SpecMapping>::spec_forward);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);

    // The base move writes the low halfword, with the sign in every bit above it.
    let base: u64 = if n >> 31u32 == 0 {
        lo as u64
    } else {
        0xffff_ffff_ffff_0000 | lo as u64
    };
    let base_bits = Bits::<64>::new(base as nat);
    let after_base = fall_through(state.set_x(d, base_bits));
    if n >> 31u32 == 0 {
        // A non-negative value takes `MOVZ`, which writes zeros above.
        properties::lemma_movz_64_movewide_bitwise(
            state,
            Bits::<2>::new(0),
            Bits::<16>::new(lo as nat),
            rd,
        );
        assert((lo as u64) << 0u64 == lo as u64) by (bit_vector);
    } else {
        // A negative value takes `MOVN` of the complement, which writes ones above.
        properties::lemma_movn_64_movewide_bitwise(
            state,
            Bits::<2>::new(0),
            Bits::<16>::new((!lo) as nat),
            rd,
        );
        assert(!(((!lo) as u64) << 0u64) == 0xffff_ffff_ffff_0000 | lo as u64) by (bit_vector);
    }
    assert(aarch64_step(insts[0], state) == Some(Aarch64Execution::retired(after_base)));

    // `MOVK` writes the high halfword over the base, at shift 16, which makes `v`.
    //
    // It reads the base back from the register, unless that is the zero
    // register, whose writes leave the machine as it was.
    properties::lemma_movk_64_movewide_bitwise(
        after_base,
        Bits::<2>::new(1),
        Bits::<16>::new(hi as nat),
        rd,
    );
    if d < num_gprs() {
        state.lemma_set_x_same::<64>(d, base_bits);
    }
    assert((base & !(0xffffu64 << 16u64)) | ((hi as u64) << 16u64) == v) by (bit_vector)
        requires
            v == n as i32 as u64,
            lo == (n & 0xffff) as u16,
            hi == (n >> 16u32) as u16,
            base == if n >> 31u32 == 0 {
                lo as u64
            } else {
                0xffff_ffff_ffff_0000 | lo as u64
            },
    ;
    assert(aarch64_step(insts[1], after_base) == Some(
        Aarch64Execution::retired(fall_through(after_base.set_x(d, Bits::<64>::new(v as nat)))),
    ));

    // Running the two is running `MOVK` from where the base move left off.
    lemma_aarch64_run_one(insts[0], state);
    lemma_aarch64_run_one(insts[1], after_base);
    assert(insts =~= seq![insts[0]] + seq![insts[1]]);
    lemma_aarch64_run_append(seq![insts[0]], seq![insts[1]], state);

    // `MOVK`'s write replaces the base move's, and the run falls through by both
    // instructions.
    state.lemma_set_x_overwrite::<64, 64>(d, base_bits, Bits::<64>::new(v as nat));
    lemma_fall_through_by_compose(state.set_x(d, Bits::<64>::new(v as nat)), 1, 1);
}

} // verus!
