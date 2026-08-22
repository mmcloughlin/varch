//! What executing an instruction produces.
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction execution ended.
///
/// An instruction that stops early having retired ran to completion, which is
/// how the architecture ends one that does nothing.
pub ghost enum Outcome {
    /// Ran to completion.
    Completed,
    /// Took an exception, because the encoding is not an instruction this
    /// machine executes.
    Undefined,
}

/// The machine after an instruction execution, and how it ended.
///
/// The state is meaningful whether the execution completed or not. When an
/// exception occurs, the state contains any effects up to that point.
pub ghost struct Execution {
    pub state: Machine,
    pub outcome: Outcome,
}

} // verus!
