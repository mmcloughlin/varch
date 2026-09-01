//! The result of executing an instruction.
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction execution ended.
///
/// Every covered instruction retires. The cases RFC 9669 leaves undefined are
/// are in decoding, not execution.
pub ghost enum Outcome {
    /// Ran to completion.
    Retired,
}

/// The machine after an instruction execution, and how it ended.
pub ghost struct Execution {
    pub state: Machine,
    pub outcome: Outcome,
}

} // verus!
