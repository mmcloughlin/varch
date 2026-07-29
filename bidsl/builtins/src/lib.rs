//! The bidsl builtins: the core types of bidirectional mappings.
//!
//! bidsl vendors `builtins.rs` into each generated crate rather than having
//! those crates depend on this one, so each keeps its own in-crate copy. This
//! crate allows the builtin types to be independently compiled, verified, and
//! checked against `no_std`.
#![no_std]

pub mod builtins;
