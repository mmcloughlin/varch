//! Specifications emitted by semc.

// Lint relaxations for ghost code only the Verus build sees.
#![cfg_attr(
    verus_keep_ghost,
    expect(
        non_snake_case,
        reason = "names from the architecture do not match Rust conventions"
    )
)]

pub mod declarations;
pub mod encodings;
