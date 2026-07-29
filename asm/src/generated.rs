//! Modules emitted by asmgen.

// Grouped under one module so the lint relaxations they need
// live in one place.
#![expect(
    clippy::needless_pass_by_value,
    non_shorthand_field_patterns,
    unreachable_patterns,
    reason = "triggered by bidsl signatures and by the verus macro re-desugaring shorthand patterns"
)]

pub mod builtins;
mod canonical;
pub(crate) mod codec;
pub(crate) mod decode_tree;
pub mod encodings;
pub mod operands;
pub(super) mod table;
pub mod types;
mod wf;
