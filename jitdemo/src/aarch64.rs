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
        semantics::Semantics,
    },
    bidir::SpecMapping,
};

verus! {

/// The result of executing an AArch64 instruction the lowering emits.
pub open spec fn aarch64_execute(a: Inst, state: Machine) -> Option<Execution> {
    match a {
        Inst::Add64AddsubShift(x) => {
            match EncdecAdd64AddsubShift::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        Inst::Madd64aDp3src(x) => {
            match EncdecMadd64aDp3src::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        Inst::Movk64Movewide(x) => {
            match EncdecMovk64Movewide::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        Inst::Movn64Movewide(x) => {
            match EncdecMovn64Movewide::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        Inst::Movz64Movewide(x) => {
            match EncdecMovz64Movewide::spec_forward(x) {
                Some(enc) => Some(enc.execute(state)),
                None => None,
            }
        },
        _ => None,
    }
}

/// The result of executing AArch64 instructions in order.
///
/// Execution stops at the first instruction that does not retire. Each
/// instruction runs on the state the one before it left.
///
/// Control flow is not modelled. The next instruction is the next in the
/// sequence, wherever the program counter points, and the counter does not
/// advance between instructions as the machine's step would.
pub open spec fn aarch64_run(insts: Seq<Inst>, state: Machine) -> Option<Execution>
    decreases insts.len(),
{
    if insts.len() == 0 {
        Some(Execution::retired(state))
    } else {
        match aarch64_execute(insts[0], state) {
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

/// Running one instruction is equivalent to executing it.
pub(crate) proof fn lemma_aarch64_run_one(a: Inst, state: Machine)
    ensures
        aarch64_run(seq![a], state) == aarch64_execute(a, state),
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
        if let Some(e) = aarch64_execute(prefix[0], state) {
            lemma_aarch64_run_append(prefix.drop_first(), suffix, e.state);
        }
    }
}

} // verus!
