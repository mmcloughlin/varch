//! Modules emitted by asmgen.

// Grouped under one module so the lint relaxations they need
// live in one place.
#![expect(
    clippy::match_single_binding,
    unreachable_patterns,
    reason = "generated code rather than hand-written"
)]

pub mod builtins;
pub(crate) mod decode_tree;
pub mod encodings;
pub mod operands;
pub(crate) mod packing;
#[cfg(verus_keep_ghost)]
mod semantics;
pub(super) mod table;
pub mod types;
