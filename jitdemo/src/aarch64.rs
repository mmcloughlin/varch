//! Execution of the AArch64 instructions the lowering emits.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    aarch64_asm::Inst,
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, b_only_branch_imm::EncdecBOnlyBranchImm,
        ldr_32_ldst_pos::EncdecLdr32LdstPos, ldr_64_ldst_pos::EncdecLdr64LdstPos,
        ldrb_32_ldst_pos::EncdecLdrb32LdstPos, ldrh_32_ldst_pos::EncdecLdrh32LdstPos,
        ldur_32_ldst_unscaled::EncdecLdur32LdstUnscaled,
        ldur_64_ldst_unscaled::EncdecLdur64LdstUnscaled,
        ldurb_32_ldst_unscaled::EncdecLdurb32LdstUnscaled,
        ldurh_32_ldst_unscaled::EncdecLdurh32LdstUnscaled, madd_64a_dp_3src::EncdecMadd64aDp3src,
        movk_64_movewide::EncdecMovk64Movewide, movn_64_movewide::EncdecMovn64Movewide,
        movz_64_movewide::EncdecMovz64Movewide, ret_64r_branch_reg::EncdecRet64rBranchReg,
        str_32_ldst_pos::EncdecStr32LdstPos, str_64_ldst_pos::EncdecStr64LdstPos,
        strb_32_ldst_pos::EncdecStrb32LdstPos, strh_32_ldst_pos::EncdecStrh32LdstPos,
        stur_32_ldst_unscaled::EncdecStur32LdstUnscaled,
        stur_64_ldst_unscaled::EncdecStur64LdstUnscaled,
        sturb_32_ldst_unscaled::EncdecSturb32LdstUnscaled,
        sturh_32_ldst_unscaled::EncdecSturh32LdstUnscaled,
    },
    aarch64_asm::operands::{EncdecGpr, EncdecGprSp},
    aarch64_asm::types::{
        BOnlyBranchImm, Ldr32LdstPos, Ldr64LdstPos, Ldrb32LdstPos, Ldrh32LdstPos,
        Ldur32LdstUnscaled, Ldur64LdstUnscaled, Ldurb32LdstUnscaled, Ldurh32LdstUnscaled,
        Ret64rBranchReg, Str32LdstPos, Str64LdstPos, Strb32LdstPos, Strh32LdstPos,
        Stur32LdstUnscaled, Stur64LdstUnscaled, Sturb32LdstUnscaled, Sturh32LdstUnscaled,
    },
    aarch64_sem::{
        execution::{Execution, Outcome},
        machine::Machine,
        properties::{self, load, store},
        semantics::Semantics,
        step::{begin_step, fall_through, fall_through_by, step},
    },
    aslstd::bits::Bits,
    bidir::{SpecMapping, WellFormed},
    vstd::arithmetic::power2::lemma2_to64,
};

verus! {

/// The step of an instruction, through its encoding under `M`.
#[verifier::opaque]
pub open spec fn step_encoded<M: SpecMapping>(x: M::Left, state: Machine) -> Option<
    Execution,
> where M::Right: Semantics {
    match M::spec_forward(x) {
        Some(enc) => Some(step(enc, state)),
        None => None,
    }
}

/// The result of stepping an AArch64 instruction the lowering emits.
pub open spec fn aarch64_step(a: Inst, state: Machine) -> Option<Execution> {
    match a {
        Inst::Add64AddsubShift(x) => step_encoded::<EncdecAdd64AddsubShift>(x, state),
        Inst::BOnlyBranchImm(x) => step_encoded::<EncdecBOnlyBranchImm>(x, state),
        Inst::Ldr32LdstPos(x) => step_encoded::<EncdecLdr32LdstPos>(x, state),
        Inst::Ldr64LdstPos(x) => step_encoded::<EncdecLdr64LdstPos>(x, state),
        Inst::Ldrb32LdstPos(x) => step_encoded::<EncdecLdrb32LdstPos>(x, state),
        Inst::Ldrh32LdstPos(x) => step_encoded::<EncdecLdrh32LdstPos>(x, state),
        Inst::Ldur32LdstUnscaled(x) => step_encoded::<EncdecLdur32LdstUnscaled>(x, state),
        Inst::Ldur64LdstUnscaled(x) => step_encoded::<EncdecLdur64LdstUnscaled>(x, state),
        Inst::Ldurb32LdstUnscaled(x) => step_encoded::<EncdecLdurb32LdstUnscaled>(x, state),
        Inst::Ldurh32LdstUnscaled(x) => step_encoded::<EncdecLdurh32LdstUnscaled>(x, state),
        Inst::Madd64aDp3src(x) => step_encoded::<EncdecMadd64aDp3src>(x, state),
        Inst::Movk64Movewide(x) => step_encoded::<EncdecMovk64Movewide>(x, state),
        Inst::Movn64Movewide(x) => step_encoded::<EncdecMovn64Movewide>(x, state),
        Inst::Movz64Movewide(x) => step_encoded::<EncdecMovz64Movewide>(x, state),
        Inst::Ret64rBranchReg(x) => step_encoded::<EncdecRet64rBranchReg>(x, state),
        Inst::Str32LdstPos(x) => step_encoded::<EncdecStr32LdstPos>(x, state),
        Inst::Str64LdstPos(x) => step_encoded::<EncdecStr64LdstPos>(x, state),
        Inst::Strb32LdstPos(x) => step_encoded::<EncdecStrb32LdstPos>(x, state),
        Inst::Strh32LdstPos(x) => step_encoded::<EncdecStrh32LdstPos>(x, state),
        Inst::Stur32LdstUnscaled(x) => step_encoded::<EncdecStur32LdstUnscaled>(x, state),
        Inst::Stur64LdstUnscaled(x) => step_encoded::<EncdecStur64LdstUnscaled>(x, state),
        Inst::Sturb32LdstUnscaled(x) => step_encoded::<EncdecSturb32LdstUnscaled>(x, state),
        Inst::Sturh32LdstUnscaled(x) => step_encoded::<EncdecSturh32LdstUnscaled>(x, state),
        _ => None,
    }
}

/// The result of stepping AArch64 instructions in order.
///
/// Execution stops at the first instruction that does not retire. Each
/// instruction steps from the state the one before it left.
///
/// Instruction fetch is not modelled. The instructions are executed as a
/// straight-line sequence.
pub open spec fn aarch64_run(insts: Seq<Inst>, state: Machine) -> Option<Execution>
    decreases insts.len(),
{
    if insts.len() == 0 {
        Some(Execution::retired(state))
    } else {
        match aarch64_step(insts[0], state) {
            Some(e) => match e.outcome {
                Outcome::Retired => aarch64_run(insts.drop_first(), e.state),
                Outcome::Undefined => Some(e),
            },
            None => None,
        }
    }
}

/// The result of running two sequences of instructions in order.
///
/// Runs `prefix`, then `suffix` from where `prefix` left off if it retired.
pub open spec fn aarch64_run_then(prefix: Seq<Inst>, suffix: Seq<Inst>, state: Machine) -> Option<
    Execution,
> {
    match aarch64_run(prefix, state) {
        Some(e) => match e.outcome {
            Outcome::Retired => aarch64_run(suffix, e.state),
            Outcome::Undefined => Some(e),
        },
        None => None,
    }
}

/// Reports whether a straight-line sequence of instructions ends in a given
/// machine state.
///
/// Running `insts` from `state` retires every instruction, and the final
/// machine is `post` with the program counter advanced past them.
pub open spec fn aarch64_runs_straight_to(insts: Seq<Inst>, state: Machine, post: Machine) -> bool {
    aarch64_run(insts, state) == Some(Execution::retired(fall_through_by(post, insts.len())))
}

/// Running one instruction is equivalent to stepping it.
pub(crate) proof fn lemma_aarch64_run_one(a: Inst, state: Machine)
    ensures
        aarch64_run(seq![a], state) == aarch64_step(a, state),
{
    assert(seq![a].drop_first() =~= Seq::empty());
    reveal_with_fuel(aarch64_run, 2);
}

/// Running two sequences joined is equivalent to running one, then the other.
pub(crate) proof fn lemma_aarch64_run_append(prefix: Seq<Inst>, suffix: Seq<Inst>, state: Machine)
    ensures
        aarch64_run(prefix + suffix, state) == aarch64_run_then(prefix, suffix, state),
    decreases prefix.len(),
{
    if prefix.len() == 0 {
        assert(prefix + suffix =~= suffix);
    } else {
        assert((prefix + suffix)[0] == prefix[0]);
        assert((prefix + suffix).drop_first() =~= prefix.drop_first() + suffix);
        if let Some(e) = aarch64_step(prefix[0], state) {
            lemma_aarch64_run_append(prefix.drop_first(), suffix, e.state);
        }
    }
}

/// `B` moves the program counter by its label.
pub proof fn lemma_step_b(x: BOnlyBranchImm, state: Machine)
    requires
        x.wf(),
    ensures
        aarch64_step(Inst::BOnlyBranchImm(x), state) == Some(
            Execution::retired(
                Machine { pc: state.pc.add_int(x.label@ as int), ..begin_step(state) },
            ),
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(<EncdecBOnlyBranchImm as SpecMapping>::spec_forward);
    reveal(step_encoded::<EncdecBOnlyBranchImm>);
    lemma2_to64();
    if let Some(enc) = <EncdecBOnlyBranchImm as SpecMapping>::spec_forward(x) {
        properties::lemma_b_only_branch_imm_branch(begin_step(state), Bits::new(enc.imm26@ as nat));
    }
}

/// `RET` moves the program counter to the address its register holds.
pub proof fn lemma_step_ret(x: Ret64rBranchReg, state: Machine)
    requires
        x.wf(),
    ensures
        aarch64_step(Inst::Ret64rBranchReg(x), state) == Some(
            Execution::retired(
                Machine {
                    pc: state.x::<64>(x.xn.index@ as nat),
                    b_type_next: Bits::new(0),
                    ..begin_step(state)
                },
            ),
        ),
{
    broadcast use prim::group_umax_lemmas;

    reveal(<EncdecRet64rBranchReg as SpecMapping>::spec_forward);
    reveal(step_encoded::<EncdecRet64rBranchReg>);
    reveal(<EncdecGpr as SpecMapping>::spec_forward);
    lemma2_to64();
}

} // verus!
/// Write a lemma that an instruction steps as a [`load`] or [`store`] of its
/// fields.
///
/// The lemma is proved by the `properties` lemma named last, given the fields
/// of the instruction's encoding.
macro_rules! memory_step_lemma {
    (
        $(#[$doc:meta])*
        $name:ident($T:ident, $M:ident) == $access:ident::<$W:literal>($n:ident, $offset:ident, $t:ident)
            by properties::$sem:ident($($field:ident),*);
    ) => {
        verus! {
            $(#[$doc])*
            pub proof fn $name(x: $T, state: Machine)
                requires
                    x.wf(),
                ensures
                    aarch64_step(Inst::$T(x), state) == Some(Execution::retired(fall_through(
                        $access::<$W>(begin_step(state), x.$n.index@ as nat, x.$offset@ as int, x.$t.index@ as nat).state,
                    ))),
            {
                broadcast use prim::group_umax_lemmas;

                reveal(<$M as SpecMapping>::spec_forward);
                reveal(step_encoded::<$M>);
                reveal(<EncdecGpr as SpecMapping>::spec_forward);
                reveal(<EncdecGprSp as SpecMapping>::spec_forward);
                lemma2_to64();
                if let Some(enc) = <$M as SpecMapping>::spec_forward(x) {
                    properties::$sem(begin_step(state), $(Bits::new(enc.$field@ as nat)),*);
                }
            }
        }
    };
}

memory_step_lemma! {
    /// `LDR` with a scaled offset steps as a doubleword [`load`].
    lemma_step_ldr_64_ldst_pos(Ldr64LdstPos, EncdecLdr64LdstPos) == load::<64>(xn, pimm, xt)
        by properties::lemma_ldr_64_ldst_pos_load(imm12, rn, rt);
}

memory_step_lemma! {
    /// `LDUR` steps as a doubleword [`load`].
    lemma_step_ldur_64_ldst_unscaled(Ldur64LdstUnscaled, EncdecLdur64LdstUnscaled) == load::<64>(xn, simm, xt)
        by properties::lemma_ldur_64_ldst_unscaled_load(imm9, rn, rt);
}

memory_step_lemma! {
    /// `LDR` with a scaled offset steps as a word [`load`].
    lemma_step_ldr_32_ldst_pos(Ldr32LdstPos, EncdecLdr32LdstPos) == load::<32>(xn, pimm, wt)
        by properties::lemma_ldr_32_ldst_pos_load(imm12, rn, rt);
}

memory_step_lemma! {
    /// `LDUR` steps as a word [`load`].
    lemma_step_ldur_32_ldst_unscaled(Ldur32LdstUnscaled, EncdecLdur32LdstUnscaled) == load::<32>(xn, simm, wt)
        by properties::lemma_ldur_32_ldst_unscaled_load(imm9, rn, rt);
}

memory_step_lemma! {
    /// `LDRH` with a scaled offset steps as a halfword [`load`].
    lemma_step_ldrh_32_ldst_pos(Ldrh32LdstPos, EncdecLdrh32LdstPos) == load::<16>(xn, pimm, wt)
        by properties::lemma_ldrh_32_ldst_pos_load(imm12, rn, rt);
}

memory_step_lemma! {
    /// `LDURH` steps as a halfword [`load`].
    lemma_step_ldurh_32_ldst_unscaled(Ldurh32LdstUnscaled, EncdecLdurh32LdstUnscaled) == load::<16>(xn, simm, wt)
        by properties::lemma_ldurh_32_ldst_unscaled_load(imm9, rn, rt);
}

memory_step_lemma! {
    /// `LDRB` with a scaled offset steps as a byte [`load`].
    lemma_step_ldrb_32_ldst_pos(Ldrb32LdstPos, EncdecLdrb32LdstPos) == load::<8>(xn, pimm, wt)
        by properties::lemma_ldrb_32_ldst_pos_load(imm12, rn, rt);
}

memory_step_lemma! {
    /// `LDURB` steps as a byte [`load`].
    lemma_step_ldurb_32_ldst_unscaled(Ldurb32LdstUnscaled, EncdecLdurb32LdstUnscaled) == load::<8>(xn, simm, wt)
        by properties::lemma_ldurb_32_ldst_unscaled_load(imm9, rn, rt);
}

memory_step_lemma! {
    /// `STR` with a scaled offset steps as a doubleword [`store`].
    lemma_step_str_64_ldst_pos(Str64LdstPos, EncdecStr64LdstPos) == store::<64>(xn, pimm, xt)
        by properties::lemma_str_64_ldst_pos_store(imm12, rn, rt);
}

memory_step_lemma! {
    /// `STUR` steps as a doubleword [`store`].
    lemma_step_stur_64_ldst_unscaled(Stur64LdstUnscaled, EncdecStur64LdstUnscaled) == store::<64>(xn, simm, xt)
        by properties::lemma_stur_64_ldst_unscaled_store(imm9, rn, rt);
}

memory_step_lemma! {
    /// `STR` with a scaled offset steps as a word [`store`].
    lemma_step_str_32_ldst_pos(Str32LdstPos, EncdecStr32LdstPos) == store::<32>(xn, pimm, wt)
        by properties::lemma_str_32_ldst_pos_store(imm12, rn, rt);
}

memory_step_lemma! {
    /// `STUR` steps as a word [`store`].
    lemma_step_stur_32_ldst_unscaled(Stur32LdstUnscaled, EncdecStur32LdstUnscaled) == store::<32>(xn, simm, wt)
        by properties::lemma_stur_32_ldst_unscaled_store(imm9, rn, rt);
}

memory_step_lemma! {
    /// `STRH` with a scaled offset steps as a halfword [`store`].
    lemma_step_strh_32_ldst_pos(Strh32LdstPos, EncdecStrh32LdstPos) == store::<16>(xn, pimm, wt)
        by properties::lemma_strh_32_ldst_pos_store(imm12, rn, rt);
}

memory_step_lemma! {
    /// `STURH` steps as a halfword [`store`].
    lemma_step_sturh_32_ldst_unscaled(Sturh32LdstUnscaled, EncdecSturh32LdstUnscaled) == store::<16>(xn, simm, wt)
        by properties::lemma_sturh_32_ldst_unscaled_store(imm9, rn, rt);
}

memory_step_lemma! {
    /// `STRB` with a scaled offset steps as a byte [`store`].
    lemma_step_strb_32_ldst_pos(Strb32LdstPos, EncdecStrb32LdstPos) == store::<8>(xn, pimm, wt)
        by properties::lemma_strb_32_ldst_pos_store(imm12, rn, rt);
}

memory_step_lemma! {
    /// `STURB` steps as a byte [`store`].
    lemma_step_sturb_32_ldst_unscaled(Sturb32LdstUnscaled, EncdecSturb32LdstUnscaled) == store::<8>(xn, simm, wt)
        by properties::lemma_sturb_32_ldst_unscaled_store(imm9, rn, rt);
}
