//! Operand classification for instruction encodings.

use anyhow::{Result, anyhow, bail};
use heck::ToUpperCamelCase;
use mra::spec::{Case, Explanation, ExplanationKind, FieldSettings, Notation, Placeholder};

/// The kind of an instruction operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operand {
    Register(RegisterOperand),
    Enum(EnumOperand),
    Immediate(ImmediateOperand),
}

/// A register operand classified by its register file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOperand {
    pub class: RegisterClass,
    /// Width of the register-index bit-field in the encoding.
    pub index_bits: u8,
}

/// The register file an operand draws from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterClass {
    /// 64-bit general-purpose register, ZR-encoded at index 31.
    Gpr,
    /// 64-bit general-purpose register, SP-encoded at index 31.
    GprSp,
}

/// An enum operand drawn from a fixed variant list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumOperand {
    pub variants: Vec<String>,
}

/// An immediate operand of a fixed bit width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateOperand {
    pub width: u8,
}

/// Classify the operand identified by `placeholder` and its paired
/// `explanation`. The caller pairs the two by matching
/// `placeholder.link == explanation.link`.
///
/// `field_settings` provides the bit-field widths used when deriving
/// register index widths and immediate widths from
/// `explanation.encodedin`.
pub fn classify_operand(
    placeholder: &Placeholder,
    explanation: &Explanation,
    field_settings: &FieldSettings,
) -> Result<Operand> {
    if let ExplanationKind::Definition(definition) = &explanation.kind {
        // Reserved cases mark bit patterns that decode to UNDEFINED;
        // they are not valid IR values and are dropped from the variant
        // list.
        let variants = definition
            .cases
            .iter()
            .filter_map(|c| match c {
                Case::Symbol(s) => Some(sanitize_variant_ident(s)),
                Case::Reserved => None,
            })
            .collect();
        return Ok(Operand::Enum(EnumOperand { variants }));
    }

    let Notation::Variable(name) = &placeholder.notation else {
        bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        );
    };
    let class = match name.as_str() {
        "Xd" | "Xn" | "Xm" | "Wd" | "Wn" | "Wm" => RegisterClass::Gpr,
        "Xd|SP" | "Xn|SP" | "Xm|SP" => RegisterClass::GprSp,
        "amount" | "imm" => {
            let width = encoded_width(explanation, field_settings)?;
            return Ok(Operand::Immediate(ImmediateOperand { width }));
        }
        _ => bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        ),
    };
    let index_bits = encoded_width(explanation, field_settings)?;
    Ok(Operand::Register(RegisterOperand { class, index_bits }))
}

fn encoded_width(explanation: &Explanation, field_settings: &FieldSettings) -> Result<u8> {
    explanation
        .encodedin
        .as_ref()
        .ok_or_else(|| anyhow!("explanation `{}` has no encodedin", explanation.link))?
        .width(field_settings)
}

/// Normalise a raw valuetable symbol to an UpperCamelCase Rust
/// identifier. Examples: `"LSL"` -> `"Lsl"`, `"LSL #12"` ->
/// `"Lsl12"`.
fn sanitize_variant_ident(symbol: &str) -> String {
    symbol.to_upper_camel_case()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_variant_ident_examples() {
        assert_eq!(sanitize_variant_ident("LSL"), "Lsl");
        assert_eq!(sanitize_variant_ident("LSR"), "Lsr");
        assert_eq!(sanitize_variant_ident("ASR"), "Asr");
        assert_eq!(sanitize_variant_ident("ROR"), "Ror");
        assert_eq!(sanitize_variant_ident("LSL #0"), "Lsl0");
        assert_eq!(sanitize_variant_ident("LSL #12"), "Lsl12");
    }
}
