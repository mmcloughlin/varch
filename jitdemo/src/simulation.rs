//! Simulation of a BPF instruction by the AArch64 instructions it lowers to.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    crate::{
        aarch64::{
            aarch64_run, aarch64_runs_straight_to, aarch64_step, lemma_aarch64_run_append,
            lemma_aarch64_run_one, lemma_step_b, lemma_step_ldr_32_ldst_pos,
            lemma_step_ldr_64_ldst_pos, lemma_step_ldrb_32_ldst_pos, lemma_step_ldrh_32_ldst_pos,
            lemma_step_ldur_32_ldst_unscaled, lemma_step_ldur_64_ldst_unscaled,
            lemma_step_ldurb_32_ldst_unscaled, lemma_step_ldurh_32_ldst_unscaled, lemma_step_ret,
            lemma_step_str_32_ldst_pos, lemma_step_str_64_ldst_pos, lemma_step_strb_32_ldst_pos,
            lemma_step_strh_32_ldst_pos, lemma_step_stur_32_ldst_unscaled,
            lemma_step_stur_64_ldst_unscaled, lemma_step_sturb_32_ldst_unscaled,
            lemma_step_sturh_32_ldst_unscaled, step_encoded,
        },
        execution::{Execution as BpfExecution, Outcome as BpfOutcome},
        layout::Layout,
        lower::{
            BranchLabel, embed_base_addr_reg, embed_reg, embed_reg_num,
            lemma_scratch_reg_outside_embedding, spec_lower, spec_lower_add, spec_lower_goto,
            spec_lower_ldx, spec_lower_mul, spec_lower_st, spec_lower_straight, spec_lower_stx,
            spec_materialize_const, spec_scratch_reg, spec_store,
        },
        machine::{Machine as BpfMachine, num_regs},
        semantics::{
            ADD_X_ALU64, AccessSize, EXIT_K_JMP, JA_K_JMP, MEM_B_LDX, MEM_B_ST, MEM_B_STX,
            MEM_DW_LDX, MEM_DW_ST, MEM_DW_STX, MEM_H_LDX, MEM_H_ST, MEM_H_STX, MEM_W_LDX, MEM_W_ST,
            MEM_W_STX, MOV_K_ALU64, MUL_X_ALU64, execute as bpf_execute, ldx, st, step as bpf_step,
            store_value, stx,
        },
    },
    aarch64_asm::Inst as Aarch64Inst,
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, madd_64a_dp_3src::EncdecMadd64aDp3src,
        movk_64_movewide::EncdecMovk64Movewide, movn_64_movewide::EncdecMovn64Movewide,
        movz_64_movewide::EncdecMovz64Movewide,
    },
    aarch64_asm::operands::{EncdecAddsubShift, EncdecGpr},
    aarch64_asm::types::{Gpr, Ret64rBranchReg},
    aarch64_sem::{
        execution::Execution as Aarch64Execution,
        machine::{Machine as Aarch64Machine, num_gprs},
        memory::is_access_width,
        properties,
        step::{begin_step, fall_through, fall_through_by, lemma_fall_through_by_compose},
    },
    aslstd::bits::Bits,
    bidir::{SpecMapping, WellFormed},
    bpf_asm::{
        Inst as BpfInst,
        encodings::{
            add_x_alu64::EncdecAddXAlu64, exit_k_jmp::EncdecExitKJmp, ja_k_jmp::EncdecJaKJmp,
            mem_b_ldx::EncdecMemBLdx, mem_b_st::EncdecMemBSt, mem_b_stx::EncdecMemBStx,
            mem_dw_ldx::EncdecMemDwLdx, mem_dw_st::EncdecMemDwSt, mem_dw_stx::EncdecMemDwStx,
            mem_h_ldx::EncdecMemHLdx, mem_h_st::EncdecMemHSt, mem_h_stx::EncdecMemHStx,
            mem_w_ldx::EncdecMemWLdx, mem_w_st::EncdecMemWSt, mem_w_stx::EncdecMemWStx,
            mov_k_alu64::EncdecMovKAlu64, mul_x_alu64::EncdecMulXAlu64,
        },
        operands::EncdecReg,
        types::{AddXAlu64, ExitKJmp, JaKJmp, MovKAlu64, MulXAlu64, Reg},
    },
    prim::{BaseType, ScaledU16InU16, SignedI16InU16},
    vstd::arithmetic::power2::lemma2_to64,
};

verus! {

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

/// Matched machines hold the same value in a register.
proof fn lemma_matched_read(bpf: BpfMachine, aarch64: Aarch64Machine, n: nat)
    requires
        data_match(bpf, aarch64),
        n < num_regs(),
    ensures
        bpf.r(n) == aarch64.r[embed_reg_num(n) as int],
        bpf.r(n) == aarch64.x::<64>(embed_reg_num(n)),
{
    lemma2_to64();
    assert(bpf.regs[n as int] == aarch64.r[embed_reg_num(n) as int]);
}

/// Writing one value to the same register of each leaves them matched.
proof fn lemma_matched_write(bpf: BpfMachine, aarch64: Aarch64Machine, n: nat, v: Bits<64>)
    requires
        data_match(bpf, aarch64),
        n < num_regs(),
        v.wf(),
    ensures
        data_match(bpf.set_r(n, v), aarch64.set_x(embed_reg_num(n), v)),
{
    let post_bpf = bpf.set_r(n, v);
    let post_aarch64 = aarch64.set_x(embed_reg_num(n), v);
    bpf.lemma_set_r_wf(n, v);
    aarch64.lemma_set_x_wf(embed_reg_num(n), v);
    assert forall|m: nat| m < num_regs() implies (#[trigger] post_bpf.regs[m as int])
        == post_aarch64.r[embed_reg_num(m) as int] by {
        if m != n {
            assert(bpf.regs[m as int] == aarch64.r[embed_reg_num(m) as int]);
        }
    }
}

/// A BPF load and the target's load of `W` bits at the same address leave the
/// machines matched.
proof fn lemma_matched_load<const W: u64>(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    s: nat,
    offset: int,
    d: nat,
)
    requires
        data_match(bpf, aarch64),
        s < num_regs(),
        d < num_regs(),
        is_access_width(W),
        W <= 64,
    ensures
        data_match(
            bpf.set_r(d, bpf.mem::<W>(bpf.r(s).add_int(offset)).zero_extend::<64>()),
            fall_through(
                properties::load::<W>(
                    begin_step(aarch64),
                    embed_reg_num(s),
                    offset,
                    embed_reg_num(d),
                ).state,
            ),
        ),
{
    lemma_matched_read(bpf, aarch64, s);
    let address = bpf.r(s).add_int(offset);
    let data = bpf.mem::<W>(address);
    bpf.memory.lemma_read_wf::<W>(address);
    data.lemma_zero_extend_wf::<64>();
    lemma_matched_write(bpf, aarch64, d, data.zero_extend::<64>());
}

/// A BPF store and the target's store of `W` bits at the same address leave
/// the machines matched.
///
/// The target stores `v` from register `t`.
proof fn lemma_matched_store<const W: u64>(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    d: nat,
    offset: int,
    t: nat,
    v: Bits<64>,
)
    requires
        data_match(bpf, aarch64),
        d < num_regs(),
        t < num_gprs(),
        aarch64.r[t as int] == v,
        is_access_width(W),
        W <= 64,
    ensures
        data_match(
            bpf.set_mem::<W>(bpf.r(d).add_int(offset), v.slice::<0, W>()),
            fall_through(
                properties::store::<W>(begin_step(aarch64), embed_reg_num(d), offset, t).state,
            ),
        ),
{
    lemma_matched_read(bpf, aarch64, d);
}

/// Writing a register outside the BPF register embedding leaves the machines
/// matched.
proof fn lemma_matched_write_outside(bpf: BpfMachine, aarch64: Aarch64Machine, n: nat, v: Bits<64>)
    requires
        data_match(bpf, aarch64),
        n < num_gprs(),
        forall|m: nat| m < num_regs() ==> embed_reg_num(m) != n,
        v.wf(),
    ensures
        data_match(bpf, aarch64.set_x(n, v)),
{
    aarch64.lemma_set_x_wf(n, v);
    let post = aarch64.set_x(n, v);
    assert forall|m: nat| m < num_regs() implies (#[trigger] bpf.regs[m as int])
        == post.r[embed_reg_num(m) as int] by {
        assert(bpf.regs[m as int] == aarch64.r[embed_reg_num(m) as int]);
    }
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
    spec_lower(i, layout.starts, bpf.pc) matches Some(block) ==> (layout.inst_spans(
        bpf.pc,
        block.len(),
    ) ==> {
        &&& bpf_step(i, bpf) matches Some(b)
        &&& aarch64_run(block, aarch64) matches Some(r)
        &&& executions_match(b, r, layout)
    })
}

/// A BPF instruction and the AArch64 instructions it lowers to take matched
/// machines to matched machines.
pub proof fn step_simulation(bpf: BpfMachine, aarch64: Aarch64Machine, i: BpfInst, layout: Layout)
    requires
        states_match(bpf, aarch64, layout),
        i.wf(),
    ensures
        step_simulates(bpf, aarch64, i, layout),
{
    reveal(spec_lower);
    reveal(<BpfInst as WellFormed>::wf);
    match i {
        BpfInst::JaKJmp(x) => step_simulation_goto(bpf, aarch64, x, layout),
        BpfInst::ExitKJmp(x) => step_simulation_exit(bpf, aarch64, x, layout),
        _ => {
            // Both run straight, the BPF counter moved past the instruction first.
            step_simulation_straight(BpfMachine { pc: bpf.pc + 1, ..bpf }, aarch64, i);

            // The AArch64 counter lands where the next instruction's compiled
            // code starts.
            reveal(steps_match);
            if let Some(block) = spec_lower_straight(i) {
                if layout.inst_spans(bpf.pc, block.len()) {
                    layout.lemma_address_next(bpf.pc, block.len());
                }
            }
        },
    }
}

/// The simulation for `{JA, K, JMP}`.
proof fn step_simulation_goto(bpf: BpfMachine, aarch64: Aarch64Machine, x: JaKJmp, layout: Layout)
    requires
        states_match(bpf, aarch64, layout),
        x.wf(),
    ensures
        step_simulates(bpf, aarch64, BpfInst::JaKJmp(x), layout),
{
    broadcast use prim::group_umax_lemmas;

    reveal(spec_lower);
    reveal(<EncdecJaKJmp as SpecMapping>::spec_forward);
    reveal(JA_K_JMP);
    lemma2_to64();
    let starts = layout.starts;
    let target = bpf.pc + 1 + x.offset@;
    if let Some(Aarch64Inst::BOnlyBranchImm(b)) = spec_lower_goto(
        starts,
        bpf.pc,
        x.offset@ as int,
    ) {
        if layout.inst_spans(bpf.pc, 1) {
            // The label is four bytes for each word from the branch to the target.
            let bytes = 4 * (starts[target] - (starts[bpf.pc + 1] - 1));
            BranchLabel::lemma_view_of_new(bytes as i32);

            // `B` lands where the target's compiled code starts.
            lemma_aarch64_run_one(Aarch64Inst::BOnlyBranchImm(b), aarch64);
            lemma_step_b(b, aarch64);
            aarch64.pc.lemma_add_int_wf(bytes);
            layout.base.lemma_add_int_associative(4 * starts[bpf.pc] as int, bytes);
        }
    }
}

/// The simulation for `{EXIT, K, JMP}`.
proof fn step_simulation_exit(bpf: BpfMachine, aarch64: Aarch64Machine, x: ExitKJmp, layout: Layout)
    requires
        states_match(bpf, aarch64, layout),
    ensures
        step_simulates(bpf, aarch64, BpfInst::ExitKJmp(x), layout),
{
    broadcast use prim::group_umax_lemmas;

    reveal(spec_lower);
    reveal(<EncdecExitKJmp as SpecMapping>::spec_forward);
    reveal(EXIT_K_JMP);
    lemma2_to64();

    // `RET` returns through the link register and leaves the data alone.
    let ret = Ret64rBranchReg { xn: Gpr::spec_lr() };
    lemma_aarch64_run_one(Aarch64Inst::Ret64rBranchReg(ret), aarch64);
    lemma_step_ret(ret, aarch64);
    aarch64.lemma_x_wf::<64>(Gpr::spec_lr().index@ as nat);
}

/// Reports whether both executions retired with matching data, the BPF counter
/// where it was and the AArch64 counter past `block`.
#[verifier::opaque]
spec fn steps_match(
    b: BpfExecution,
    r: Aarch64Execution,
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    block: Seq<Aarch64Inst>,
) -> bool {
    &&& b.outcome is Retired
    &&& r.outcome is Retired
    &&& data_match(b.state, r.state)
    &&& b.state.pc == bpf.pc
    &&& r.state.pc == aarch64.pc.add_int(4 * block.len() as int)
}

/// A straight-line BPF instruction and the AArch64 instructions it lowers to
/// take matching data to matching data.
///
/// Executing the BPF instruction leaves its counter where it was, since a step
/// moves it first, and the AArch64 counter ends past the instructions.
proof fn step_simulation_straight(bpf: BpfMachine, aarch64: Aarch64Machine, i: BpfInst)
    requires
        data_match(bpf, aarch64),
        i.wf(),
    ensures
        spec_lower_straight(i) matches Some(block) ==> {
            &&& bpf_execute(i, bpf) matches Some(b)
            &&& aarch64_run(block, aarch64) matches Some(r)
            &&& steps_match(b, r, bpf, aarch64, block)
        },
{
    reveal(spec_lower_straight);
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
        BpfInst::MemDwLdx(x) => {
            reveal(<EncdecMemDwLdx as SpecMapping>::spec_forward);
            reveal(MEM_DW_LDX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_ldx(bpf, aarch64, AccessSize::DW, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_ldx(AccessSize::DW, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemDwStx(x) => {
            reveal(<EncdecMemDwStx as SpecMapping>::spec_forward);
            reveal(MEM_DW_STX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_stx(bpf, aarch64, AccessSize::DW, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_stx(AccessSize::DW, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemDwSt(x) => {
            reveal(<EncdecMemDwSt as SpecMapping>::spec_forward);
            reveal(MEM_DW_ST);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_st(bpf, aarch64, AccessSize::DW, x.dst, x.offset, x.imm@);
        },
        BpfInst::MemWLdx(x) => {
            reveal(<EncdecMemWLdx as SpecMapping>::spec_forward);
            reveal(MEM_W_LDX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_ldx(bpf, aarch64, AccessSize::W, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_ldx(AccessSize::W, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemWStx(x) => {
            reveal(<EncdecMemWStx as SpecMapping>::spec_forward);
            reveal(MEM_W_STX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_stx(bpf, aarch64, AccessSize::W, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_stx(AccessSize::W, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemWSt(x) => {
            reveal(<EncdecMemWSt as SpecMapping>::spec_forward);
            reveal(MEM_W_ST);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_st(bpf, aarch64, AccessSize::W, x.dst, x.offset, x.imm@);
        },
        BpfInst::MemHLdx(x) => {
            reveal(<EncdecMemHLdx as SpecMapping>::spec_forward);
            reveal(MEM_H_LDX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_ldx(bpf, aarch64, AccessSize::H, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_ldx(AccessSize::H, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemHStx(x) => {
            reveal(<EncdecMemHStx as SpecMapping>::spec_forward);
            reveal(MEM_H_STX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_stx(bpf, aarch64, AccessSize::H, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_stx(AccessSize::H, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemHSt(x) => {
            reveal(<EncdecMemHSt as SpecMapping>::spec_forward);
            reveal(MEM_H_ST);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_st(bpf, aarch64, AccessSize::H, x.dst, x.offset, x.imm@);
        },
        BpfInst::MemBLdx(x) => {
            reveal(<EncdecMemBLdx as SpecMapping>::spec_forward);
            reveal(MEM_B_LDX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_ldx(bpf, aarch64, AccessSize::B, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_ldx(AccessSize::B, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemBStx(x) => {
            reveal(<EncdecMemBStx as SpecMapping>::spec_forward);
            reveal(MEM_B_STX);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_stx(bpf, aarch64, AccessSize::B, x.dst, x.src, x.offset);
            if let Some(a) = spec_lower_stx(AccessSize::B, x.dst, x.src, x.offset@) {
                lemma_aarch64_run_one(a, aarch64);
            }
        },
        BpfInst::MemBSt(x) => {
            reveal(<EncdecMemBSt as SpecMapping>::spec_forward);
            reveal(MEM_B_ST);
            reveal(<EncdecReg as SpecMapping>::spec_forward);
            step_simulation_st(bpf, aarch64, AccessSize::B, x.dst, x.offset, x.imm@);
        },
        _ => {},
    }
}

/// The simulation for `{ADD, X, ALU64}`.
proof fn step_simulation_add(bpf: BpfMachine, aarch64: Aarch64Machine, x: AddXAlu64)
    requires
        data_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::AddXAlu64(x), bpf) matches Some(b) && aarch64_step(
            spec_lower_add(x),
            aarch64,
        ) matches Some(r) && steps_match(b, r, bpf, aarch64, seq![spec_lower_add(x)]),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(<EncdecAddXAlu64 as SpecMapping>::spec_forward);
    reveal(ADD_X_ALU64);
    reveal(<EncdecReg as SpecMapping>::spec_forward);
    reveal(<EncdecAdd64AddsubShift as SpecMapping>::spec_forward);
    reveal(step_encoded::<EncdecAdd64AddsubShift>);
    reveal(<EncdecAddsubShift as SpecMapping>::spec_forward);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let s = x.src.index@ as nat;

    // The shifted source operand is the register itself.
    aarch64.lemma_x_wf::<64>(embed_reg_num(s));
    aarch64.x::<64>(embed_reg_num(s)).lemma_lsl_zero();

    // Both sides read the same operands.
    lemma_matched_read(bpf, aarch64, d);
    lemma_matched_read(bpf, aarch64, s);

    // Both sides write the same value to the destination.
    let result = bpf.r(d).add(bpf.r(s));
    bpf.r(d).lemma_add_wf(bpf.r(s));
    lemma_matched_write(bpf, aarch64, d, result);
}

/// The simulation for `{MUL, X, ALU64}`.
proof fn step_simulation_mul(bpf: BpfMachine, aarch64: Aarch64Machine, x: MulXAlu64)
    requires
        data_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::MulXAlu64(x), bpf) matches Some(b) && aarch64_step(
            spec_lower_mul(x),
            aarch64,
        ) matches Some(r) && steps_match(b, r, bpf, aarch64, seq![spec_lower_mul(x)]),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(<EncdecMulXAlu64 as SpecMapping>::spec_forward);
    reveal(MUL_X_ALU64);
    reveal(<EncdecReg as SpecMapping>::spec_forward);
    reveal(<EncdecMadd64aDp3src as SpecMapping>::spec_forward);
    reveal(step_encoded::<EncdecMadd64aDp3src>);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let s = x.src.index@ as nat;

    // Both sides read the same operands.
    lemma_matched_read(bpf, aarch64, d);
    lemma_matched_read(bpf, aarch64, s);

    // Both sides write the same value to the destination.
    let product = (bpf.r(d).uint() * bpf.r(s).uint()) as int;
    let result = Bits::<64>::trunc(product);
    Bits::<64>::lemma_trunc_wf(product);
    lemma_matched_write(bpf, aarch64, d, result);
}

/// The simulation for a load of `size`.
proof fn step_simulation_ldx(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    size: AccessSize,
    dst: Reg,
    src: Reg,
    offset: SignedI16InU16<1, 65535>,
)
    requires
        data_match(bpf, aarch64),
        dst.wf(),
        src.wf(),
        offset.wf(),
    ensures
        spec_lower_ldx(size, dst, src, offset@) matches Some(a) ==> aarch64_step(
            a,
            aarch64,
        ) matches Some(r) && steps_match(
            ldx(
                bpf,
                size,
                Bits::new(offset.spec_bits()@ as nat),
                Bits::new(src.index@ as nat),
                Bits::new(dst.index@ as nat),
            ),
            r,
            bpf,
            aarch64,
            seq![a],
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(spec_lower_ldx);

    lemma2_to64();
    let d = dst.index@ as nat;
    let s = src.index@ as nat;
    let o = offset@;

    // The BPF address is the base plus the offset.
    bpf.r(s).lemma_add_sign_extend(Bits::<16>::new(offset.spec_bits()@ as nat));

    // Both sides load the same bits, in whichever form the lowering took.
    match spec_lower_ldx(size, dst, src, o) {
        Some(Aarch64Inst::Ldr32LdstPos(a)) => {
            ScaledU16InU16::<4, 4095>::lemma_view_of_new(o as u16);
            lemma_step_ldr_32_ldst_pos(a, aarch64);
            lemma_matched_load::<32>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldur32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_ldur_32_ldst_unscaled(a, aarch64);
            lemma_matched_load::<32>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldrh32LdstPos(a)) => {
            ScaledU16InU16::<2, 4095>::lemma_view_of_new(o as u16);
            lemma_step_ldrh_32_ldst_pos(a, aarch64);
            lemma_matched_load::<16>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldurh32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_ldurh_32_ldst_unscaled(a, aarch64);
            lemma_matched_load::<16>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldrb32LdstPos(a)) => {
            lemma_step_ldrb_32_ldst_pos(a, aarch64);
            lemma_matched_load::<8>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldurb32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_ldurb_32_ldst_unscaled(a, aarch64);
            lemma_matched_load::<8>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldr64LdstPos(a)) => {
            ScaledU16InU16::<8, 4095>::lemma_view_of_new(o as u16);
            lemma_step_ldr_64_ldst_pos(a, aarch64);
            lemma_matched_load::<64>(bpf, aarch64, s, o as int, d);
        },
        Some(Aarch64Inst::Ldur64LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_ldur_64_ldst_unscaled(a, aarch64);
            lemma_matched_load::<64>(bpf, aarch64, s, o as int, d);
        },
        _ => {},
    }
}

/// The simulation for a store of `size` from a register.
proof fn step_simulation_stx(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    size: AccessSize,
    dst: Reg,
    src: Reg,
    offset: SignedI16InU16<1, 65535>,
)
    requires
        data_match(bpf, aarch64),
        dst.wf(),
        src.wf(),
        offset.wf(),
    ensures
        spec_lower_stx(size, dst, src, offset@) matches Some(a) ==> aarch64_step(
            a,
            aarch64,
        ) matches Some(r) && steps_match(
            stx(
                bpf,
                size,
                Bits::new(offset.spec_bits()@ as nat),
                Bits::new(src.index@ as nat),
                Bits::new(dst.index@ as nat),
            ),
            r,
            bpf,
            aarch64,
            seq![a],
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(spec_lower_stx);

    lemma2_to64();
    let s = src.index@ as nat;

    // The target's source register holds the BPF source.
    lemma_matched_read(bpf, aarch64, s);
    step_simulation_store_value(bpf, aarch64, size, dst, offset, embed_reg(src), bpf.r(s));
}

/// The simulation for a store of `size` from an immediate.
proof fn step_simulation_st(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    size: AccessSize,
    dst: Reg,
    offset: SignedI16InU16<1, 65535>,
    imm: u32,
)
    requires
        data_match(bpf, aarch64),
        dst.wf(),
        offset.wf(),
    ensures
        spec_lower_st(size, dst, offset@, imm) matches Some(lowered) ==> aarch64_run(
            lowered,
            aarch64,
        ) matches Some(r) && steps_match(
            st(
                bpf,
                size,
                Bits::new(imm as nat),
                Bits::new(offset.spec_bits()@ as nat),
                Bits::new(dst.index@ as nat),
            ),
            r,
            bpf,
            aarch64,
            lowered,
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(spec_lower_st);
    reveal(st);

    lemma2_to64();
    let t = spec_scratch_reg();
    let ti = t.index@ as nat;
    let v = Bits::<64>::new(spec_sign_extend_32(imm) as nat);

    // The constant leaves the immediate sign extended in the scratch register
    // and the machines matched.
    let constant = spec_materialize_const(t, imm);
    lemma_materialize_const(t, imm, aarch64);
    lemma_scratch_reg_outside_embedding();
    lemma_matched_write_outside(bpf, aarch64, ti, v);
    let after = fall_through_by(aarch64.set_x(ti, v), constant.len());

    // Both sides store the immediate sign extended.
    Bits::<32>::new(imm as nat).lemma_sign_extend_u32_u64();
    step_simulation_store_value(bpf, after, size, dst, offset, t, v);

    // The store runs from where the constant left off.
    lemma_fall_through_by_compose(aarch64.set_x(ti, v), constant.len(), 1);
    if let Some(a) = spec_store(size, t, embed_base_addr_reg(dst), offset@) {
        lemma_aarch64_run_one(a, after);
        lemma_aarch64_run_append(constant, seq![a], aarch64);
    }
}

/// The simulation for a store of `size` from AArch64 register `t` holding `v`.
proof fn step_simulation_store_value(
    bpf: BpfMachine,
    aarch64: Aarch64Machine,
    size: AccessSize,
    dst: Reg,
    offset: SignedI16InU16<1, 65535>,
    t: Gpr,
    v: Bits<64>,
)
    requires
        data_match(bpf, aarch64),
        dst.wf(),
        offset.wf(),
        t.wf(),
        t.index@ < num_gprs(),
        aarch64.r[t.index@ as int] == v,
    ensures
        spec_store(size, t, embed_base_addr_reg(dst), offset@) matches Some(a) ==> aarch64_step(
            a,
            aarch64,
        ) matches Some(r) && steps_match(
            store_value(
                bpf,
                size,
                v,
                Bits::new(offset.spec_bits()@ as nat),
                Bits::new(dst.index@ as nat),
            ),
            r,
            bpf,
            aarch64,
            seq![a],
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(spec_store);
    reveal(store_value);

    lemma2_to64();
    let d = dst.index@ as nat;
    let ti = t.index@ as nat;
    let o = offset@;

    // The BPF address is the base plus the offset.
    bpf.r(d).lemma_add_sign_extend(Bits::<16>::new(offset.spec_bits()@ as nat));

    // Both sides store the same bits, in whichever form the lowering took.
    match spec_store(size, t, embed_base_addr_reg(dst), o) {
        Some(Aarch64Inst::Str32LdstPos(a)) => {
            ScaledU16InU16::<4, 4095>::lemma_view_of_new(o as u16);
            lemma_step_str_32_ldst_pos(a, aarch64);
            lemma_matched_store::<32>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Stur32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_stur_32_ldst_unscaled(a, aarch64);
            lemma_matched_store::<32>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Strh32LdstPos(a)) => {
            ScaledU16InU16::<2, 4095>::lemma_view_of_new(o as u16);
            lemma_step_strh_32_ldst_pos(a, aarch64);
            lemma_matched_store::<16>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Sturh32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_sturh_32_ldst_unscaled(a, aarch64);
            lemma_matched_store::<16>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Strb32LdstPos(a)) => {
            lemma_step_strb_32_ldst_pos(a, aarch64);
            lemma_matched_store::<8>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Sturb32LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_sturb_32_ldst_unscaled(a, aarch64);
            lemma_matched_store::<8>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Str64LdstPos(a)) => {
            ScaledU16InU16::<8, 4095>::lemma_view_of_new(o as u16);
            lemma_step_str_64_ldst_pos(a, aarch64);
            // The doubleword stored is the whole value.
            assert(v.slice::<0, 64>() == v);
            lemma_matched_store::<64>(bpf, aarch64, d, o as int, ti, v);
        },
        Some(Aarch64Inst::Stur64LdstUnscaled(a)) => {
            SignedI16InU16::<1, 511>::lemma_view_of_new(o);
            lemma_step_stur_64_ldst_unscaled(a, aarch64);
            // The doubleword stored is the whole value.
            assert(v.slice::<0, 64>() == v);
            lemma_matched_store::<64>(bpf, aarch64, d, o as int, ti, v);
        },
        _ => {},
    }
}

/// The simulation for `{MOV, K, ALU64}`.
proof fn step_simulation_mov(bpf: BpfMachine, aarch64: Aarch64Machine, x: MovKAlu64)
    requires
        data_match(bpf, aarch64),
        x.wf(),
    ensures
        bpf_execute(BpfInst::MovKAlu64(x), bpf) matches Some(b) && aarch64_run(
            spec_materialize_const(embed_reg(x.dst), x.imm@),
            aarch64,
        ) matches Some(r) && steps_match(
            b,
            r,
            bpf,
            aarch64,
            spec_materialize_const(embed_reg(x.dst), x.imm@),
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(steps_match);
    reveal(<EncdecMovKAlu64 as SpecMapping>::spec_forward);
    reveal(MOV_K_ALU64);
    reveal(<EncdecReg as SpecMapping>::spec_forward);

    lemma2_to64();
    let d = x.dst.index@ as nat;
    let n = x.imm@;

    // Both sides sign extend the immediate the same way.
    Bits::<32>::new(n as nat).lemma_sign_extend_u32_u64();

    // The AArch64 side materializes the immediate in the destination.
    lemma_materialize_const(embed_reg(x.dst), n, aarch64);

    // Both sides write the same value to the destination.
    lemma_matched_write(bpf, aarch64, d, Bits::new(spec_sign_extend_32(n) as nat));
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
        properties::lemma_movz_64_movewide_bitwise(state, Bits::new(0), Bits::new(lo as nat), rd);
        assert((lo as u64) << 0u64 == lo as u64) by (bit_vector);
    } else {
        // A negative value takes `MOVN` of the complement, which writes ones above.
        properties::lemma_movn_64_movewide_bitwise(
            state,
            Bits::new(0),
            Bits::new((!lo) as nat),
            rd,
        );
        assert(!(((!lo) as u64) << 0u64) == 0xffff_ffff_ffff_0000 | lo as u64) by (bit_vector);
    }
    match insts[0] {
        Aarch64Inst::Movz64Movewide(_) => reveal(step_encoded::<EncdecMovz64Movewide>),
        Aarch64Inst::Movn64Movewide(_) => reveal(step_encoded::<EncdecMovn64Movewide>),
        _ => {},
    }
    assert(aarch64_step(insts[0], state) == Some(Aarch64Execution::retired(after_base)));

    // `MOVK` writes the high halfword over the base, at shift 16, which makes `v`.
    //
    // It reads the base back from the register, unless that is the zero
    // register, whose writes leave the machine as it was.
    properties::lemma_movk_64_movewide_bitwise(after_base, Bits::new(1), Bits::new(hi as nat), rd);
    if d < num_gprs() {
        state.lemma_set_x_same(d, base_bits);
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
    reveal(step_encoded::<EncdecMovk64Movewide>);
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
    state.lemma_set_x_overwrite(d, base_bits, Bits::<64>::new(v as nat));
    lemma_fall_through_by_compose(state.set_x(d, Bits::<64>::new(v as nat)), 1, 1);
}

} // verus!
