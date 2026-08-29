//! The `Semantics` trait for types that describe an instruction's behavior.
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
use crate::{execution::Execution, machine::Machine};

verus! {

/// The effect an instruction has on machine state.
pub trait Semantics: Sized {
    /// The machine after executing on `state`, and how the execution ended.
    spec fn execute(self, state: Machine) -> Execution;
}

} // verus!
