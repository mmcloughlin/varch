//! The result of executing an instruction.
#![expect(
    missing_debug_implementations,
    reason = "ghost types cannot implement Debug"
)]
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction execution ended.
///
/// Every covered instruction retires or exits. The cases RFC 9669 leaves
/// undefined are in decoding, not execution.
pub ghost enum Outcome {
    /// Ran to completion.
    Retired,
    /// Returned from the program.
    Exited,
}

/// The machine after an instruction execution, and how it ended.
pub ghost struct Execution {
    pub state: Machine,
    pub outcome: Outcome,
}

} // verus!
