//! Convenience re-exports providing the standard vocabulary for derived
//! specifications (`use crate::prelude::*;`).
pub use crate::bits::Bits;
pub use crate::execution::{Execution, Outcome};
pub use crate::generated::declarations::*;
pub use crate::machine::{Machine, Pstate};

#[cfg(verus_keep_ghost)]
pub use crate::{
    asserted,
    integer::{abs, divrm, modulo, shl},
    unreachable,
};
