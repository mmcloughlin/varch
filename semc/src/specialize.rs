//! Specializing an encoding's pseudocode against the bits the encoding fixes.
//!
//! Walks the function an encoding binds to, computing everything those bits
//! determine and emitting semantics for the rest. A call the boundary table
//! does not name is inlined rather than kept.

mod builder;
mod locals;
