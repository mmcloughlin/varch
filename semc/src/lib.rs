//! Derives the semantics of an AArch64 encoding from Arm's pseudocode.
//!
//! The architecture states what an instruction does in ASL, once per
//! instruction, as a function over the 32-bit word. A consumer that reasons
//! about a program needs something narrower: what one *encoding* means, in a
//! form a proof tool can read. Specialization is the bridge. It runs the
//! pseudocode with the bits the encoding fixes filled in and the operand
//! fields left free, and keeps what could not be folded away. That leftover is
//! the residual: the encoding's semantics, with everything the encoding
//! already settled taken out.
//!
//! The intent is that a residual becomes a machine-checkable specification, so
//! an instruction's meaning is derived from Arm's own description rather than
//! restated by hand. Emitting one is not built yet.
//!
//! [`ir`] is what a residual is and [`value`] is what specialization knows
//! about a term while it builds one. A residual writes itself back as ASL
//! through its `Display`.

pub mod ir;
mod print;
pub mod value;
