//! Macros that instantiate a verified assembler from `asmgen` output.
#![no_std]
#![forbid(unsafe_code)]
#![expect(
    clippy::crate_in_macro_def,
    reason = "the macros name modules of the crate they expand in"
)]

// Re-export the macros' external crate dependencies.
//
// Macros refer to external crates through `$crate`. The paths then resolve
// wherever the macros are invoked.
#[doc(hidden)]
pub mod __private {
    pub use bidir;
    pub use paste;
    pub use prim;
    pub use vstd;
}

mod decode;
mod encoding;
mod packing;
mod printer;
mod properties;
mod recommended;

/// Instantiate the assembler at the crate root.
///
/// This macro depends on the `asmgen`-generated modules declared as
/// `mod generated`.
#[macro_export]
macro_rules! assembler {
    () => {
        #[doc(inline)]
        pub use crate::encoding::{Fields, Inst, Word};
        pub use crate::generated::word::Uint;

        $crate::encoding_module!();
        $crate::packing_module!();
        $crate::decode_module!();
        $crate::properties_module!();
        $crate::recommended_module!();
    };
}
