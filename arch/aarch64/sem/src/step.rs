//! The instruction step.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::{
    execution::{Execution, Outcome},
    machine::Machine,
    semantics::Semantics,
};
#[cfg(verus_keep_ghost)]
use vstd::arithmetic::{
    div_mod::lemma_add_mod_noop_right,
    power2::{lemma2_to64, pow2},
};

verus! {

/// Perform a single instruction step on the machine state.
///
/// Initialize `state` for a new instruction step, then execute `inst` and
/// advance machine state. The program counter falls through to the next
/// instruction unless `inst` took a branch, as indicated by the
/// [`Machine::branch_taken`] flag.
///
/// The machine does not model exceptions. If the instruction takes an
/// exception, its execution is returned unchanged.
pub open spec fn step<S: Semantics>(inst: S, state: Machine) -> Execution {
    let exec = inst.execute(begin_step(state));
    match exec.outcome {
        Outcome::Retired if exec.state.branch_taken => Execution::retired(begin_step(exec.state)),
        Outcome::Retired => Execution::retired(fall_through(exec.state)),
        Outcome::Undefined => exec,
    }
}

/// The machine ready to begin an instruction step.
pub open spec fn begin_step(state: Machine) -> Machine {
    Machine { branch_taken: false, ..state }
}

/// The machine advanced to the next instruction.
pub open spec fn fall_through(state: Machine) -> Machine {
    fall_through_by(state, 1)
}

/// The machine advanced by `n` straight-line instructions.
pub open spec fn fall_through_by(state: Machine, n: nat) -> Machine {
    if n == 0 {
        state
    } else {
        // Every A64 instruction is four bytes.
        Machine { pc: state.pc.add_int(4 * n as int), ..begin_step(state) }
    }
}

/// Falling through by `m` instructions and then by `n` is falling through by
/// `m + n`.
pub proof fn lemma_fall_through_by_compose(state: Machine, m: nat, n: nat)
    ensures
        fall_through_by(fall_through_by(state, m), n) == fall_through_by(state, m + n),
{
    lemma2_to64();
    lemma_add_mod_noop_right(4 * n as int, state.pc.x + 4 * m as int, pow2(64) as int);
}

#[cfg(verus_keep_ghost)]
mod spec_tests {
    use super::*;

    /// An instruction that retires without branching falls through.
    proof fn test_falls_through<S: Semantics>(inst: S, state: Machine)
        requires
            inst.execute(begin_step(state)).outcome is Retired,
            !inst.execute(begin_step(state)).state.branch_taken,
    {
        let exec = inst.execute(begin_step(state));
        assert(step(inst, state) == Execution { state: fall_through(exec.state), ..exec });
    }

    /// After a branch, the step leaves the program counter alone and clears
    /// `branch_taken`.
    proof fn test_branch_stays<S: Semantics>(inst: S, state: Machine)
        requires
            inst.execute(begin_step(state)).outcome is Retired,
            inst.execute(begin_step(state)).state.branch_taken,
    {
        let exec = inst.execute(begin_step(state));
        assert(step(inst, state) == Execution { state: begin_step(exec.state), ..exec });
    }

    /// The step returns an exception unchanged.
    proof fn test_exception_unchanged<S: Semantics>(inst: S, state: Machine)
        requires
            inst.execute(begin_step(state)).outcome is Undefined,
    {
        assert(step(inst, state) == inst.execute(begin_step(state)));
    }

    /// The step ignores a `branch_taken` left by an earlier instruction.
    proof fn test_ignores_stale_branch_taken<S: Semantics>(inst: S, state: Machine, stale: bool) {
        assert(step(inst, Machine { branch_taken: stale, ..state }) == step(inst, state));
    }

    /// Falling through by no instructions leaves the machine unchanged.
    proof fn test_fall_through_by_zero(state: Machine) {
        assert(fall_through_by(state, 0) == state);
    }

}

} // verus!
