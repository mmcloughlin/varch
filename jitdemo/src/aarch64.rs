//! Execution of the AArch64 instructions the lowering emits.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use {
    aarch64_asm::Inst,
    aarch64_asm::encodings::{
        add_64_addsub_shift::EncdecAdd64AddsubShift, madd_64a_dp_3src::EncdecMadd64aDp3src,
        movk_64_movewide::EncdecMovk64Movewide, movn_64_movewide::EncdecMovn64Movewide,
        movz_64_movewide::EncdecMovz64Movewide,
    },
    aarch64_sem::{
        execution::{Execution, Outcome},
        machine::Machine,
        step::{fall_through_by, step},
    },
    bidir::SpecMapping,
};

verus! {

/// The result of stepping an AArch64 instruction the lowering emits.
pub open spec fn aarch64_step(a: Inst, state: Machine) -> Option<Execution> {
    match a {
        Inst::Add64AddsubShift(x) => {
            match EncdecAdd64AddsubShift::spec_forward(x) {
                Some(enc) => Some(step(enc, state)),
                None => None,
            }
        },
        Inst::Madd64aDp3src(x) => {
            match EncdecMadd64aDp3src::spec_forward(x) {
                Some(enc) => Some(step(enc, state)),
                None => None,
            }
        },
        Inst::Movk64Movewide(x) => {
            match EncdecMovk64Movewide::spec_forward(x) {
                Some(enc) => Some(step(enc, state)),
                None => None,
            }
        },
        Inst::Movn64Movewide(x) => {
            match EncdecMovn64Movewide::spec_forward(x) {
                Some(enc) => Some(step(enc, state)),
                None => None,
            }
        },
        Inst::Movz64Movewide(x) => {
            match EncdecMovz64Movewide::spec_forward(x) {
                Some(enc) => Some(step(enc, state)),
                None => None,
            }
        },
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
    assert(seq![a].drop_first() =~= Seq::<Inst>::empty());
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

} // verus!
