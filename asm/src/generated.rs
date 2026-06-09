//! Modules emitted by asmgen.

// Grouped under one module so the lint relaxations they need
// live in one place.
#![expect(
    clippy::needless_pass_by_value,
    clippy::redundant_field_names,
    non_shorthand_field_patterns,
    unreachable_patterns,
    reason = "bidsl emits patterns and signatures that trigger these lints"
)]

mod canonical;
pub(crate) mod codec;
pub(crate) mod decode_tree;
pub mod encodings;
pub mod operands;
pub(super) mod table;
pub mod types;
