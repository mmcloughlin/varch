//! The `Semantics` trait for types that describe an instruction's behavior.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::{execution::Execution, machine::Machine};

verus! {

/// The effect an instruction has on machine state.
///
/// This is the instruction's behavior alone. It is executed within the
/// [instruction step](crate::step), which does the rest of the cycle, such as
/// advancing the program counter and resetting state before executing the next
/// instruction.
pub trait Semantics: Sized {
    /// The machine after executing on `state`, and how the execution ended.
    spec fn execute(self, state: Machine) -> Execution;
}

} // verus!
