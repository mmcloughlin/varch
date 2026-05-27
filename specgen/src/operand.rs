//! Operand classification for instruction encodings.

use anyhow::{Result, bail};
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
            let width = bit_field_width(&explanation.encodedin, field_settings)?;
            return Ok(Operand::Immediate(ImmediateOperand { width }));
        }
        _ => bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        ),
    };
    let index_bits = bit_field_width(&explanation.encodedin, field_settings)?;
    Ok(Operand::Register(RegisterOperand { class, index_bits }))
}

fn bit_field_width(name: &str, field_settings: &FieldSettings) -> Result<u8> {
    // Out of scope: compound encodedin expressions like `(a :: b)`
    // or slice notation `cmode[2:1]`.
    if !is_bare_identifier(name) {
        bail!("unsupported encodedin expression: {name}");
    }
    let setting = field_settings
        .fields
        .iter()
        .find(|fs| fs.field.name.as_deref() == Some(name))
        .ok_or_else(|| anyhow::anyhow!("field `{name}` not in field settings"))?;
    Ok(setting.setting.width().try_into()?)
}

fn is_bare_identifier(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !(first.is_ascii_alphabetic() || first == '_') {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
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
