//! Instructions RFC 9669 defined outside of the appendix and IANA registry.
//!
//! The IANA registry was created from the RFC's Appendix A. However, the
//! sign-extending loads (Section 5.2) were left out. This module builds the
//! missing instructions by transcribing from prose descriptions and populating
//! opcodes from tables.

use anyhow::Result;
use bpf_iana::spec::{Constraint, Instruction, Reference};

use crate::naming::Tables;

/// The sign-extending loads, `{MEMSX, <size>, LDX}`.
///
/// Section 5.2: "dst = *(signed size *) (src + offset)", where the size is
/// "one of: B, H, or W, and 'signed size' is one of: s8, s16, or s32."
pub fn sign_extending_loads(tables: &Tables) -> Result<Vec<Instruction>> {
    let mut loads = Vec::new();
    for (size, signed) in [("B", "s8"), ("H", "s16"), ("W", "s32")] {
        loads.push(Instruction {
            opcode: tables.load_store_opcode("MEMSX", size, "LDX")?,
            src_reg: Constraint::Any,
            offset: Constraint::Any,
            // Section 3.1: "Unused fields SHALL be cleared to zero."
            imm: Constraint::Fixed(0),
            description: format!("dst = *({signed} *)(src + offset)").parse()?,
            // Section 2.4: base32 "includes all instructions defined in this
            // specification unless otherwise noted".
            groups: vec!["base32".to_string()],
            reference: Reference {
                document: "rfc9669".to_string(),
                location: "RFC 9669, Section 5.2 (Sign-Extension Load Operations)".to_string(),
            },
        });
    }
    Ok(loads)
}
