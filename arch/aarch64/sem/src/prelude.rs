//! Convenience re-exports providing the standard vocabulary for derived
//! specifications (`use crate::prelude::*;`).
pub use crate::execution::{Execution, Outcome};
pub use crate::generated::declarations::*;
pub use crate::machine::{Machine, Pstate};
pub use aslstd::bits::Bits;

#[cfg(verus_keep_ghost)]
pub use aslstd::{
    asserted,
    integer::{abs, divrm, modulo, shl},
    unreachable,
};
