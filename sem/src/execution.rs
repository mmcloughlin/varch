//! The result of executing an instruction.
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction execution ended.
pub ghost enum Outcome {
    /// Ran to completion.
    Retired,
    /// Took an exception, because the encoding is not an instruction this
    /// machine executes.
    Undefined,
}

/// The machine after an instruction execution, and how it ended.
///
/// The state is meaningful whether the instruction retired or took an
/// exception. When an exception occurs, the state contains any effects up
/// to that point.
pub ghost struct Execution {
    pub state: Machine,
    pub outcome: Outcome,
}

} // verus!
