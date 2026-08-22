//! What executing an instruction produces.
use vstd::prelude::*;

use crate::machine::Machine;

verus! {

/// How an instruction ended.
///
/// An instruction that stops early having retired has still run to
/// completion, which is how ASL treats one that does nothing; an undefined
/// encoding enters the exception machinery instead.
pub ghost enum Outcome {
    /// It ran to completion.
    Completed,
    /// It took an exception, because no machine executes this encoding.
    Undefined,
}

/// The machine after an instruction, and how the instruction ended.
///
/// The state is meaningful either way, since an instruction that takes an
/// exception leaves the registers it had already written.
pub ghost struct Execution {
    pub state: Machine,
    pub outcome: Outcome,
}

impl Execution {
    /// Reports whether the machine the instruction left is well formed.
    pub open spec fn wf(self) -> bool {
        self.state.wf()
    }
}

} // verus!
