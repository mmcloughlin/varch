//! What executing an instruction produces.
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction ended.
///
/// ASL ends an instruction by throwing, and what it throws tells the two
/// apart. An instruction that retires has finished; an undefined one enters
/// the exception machinery instead.
pub ghost enum Ending {
    /// It ran to completion.
    Completed,
    /// It took an exception, because no machine executes this encoding.
    Undefined,
}

/// The machine after an instruction, and how the instruction ended.
///
/// The state is meaningful either way, since an instruction that takes an
/// exception leaves the registers it had already written.
pub ghost struct Outcome {
    pub state: Machine,
    pub ending: Ending,
}

impl Outcome {
    /// Reports whether the machine the instruction left is well formed.
    pub open spec fn wf(self) -> bool {
        self.state.wf()
    }
}

} // verus!
