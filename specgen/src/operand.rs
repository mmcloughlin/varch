//! Operand classification for instruction encodings.

use anyhow::{Result, bail};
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
}

/// The register file an operand draws from.
#[derive(Debug, Clone, PartialEq, Eq)]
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
/// an immediate operand's width from `explanation.encodedin`.
pub fn classify_operand(
    placeholder: &Placeholder,
    explanation: &Explanation,
    field_settings: &FieldSettings,
) -> Result<Operand> {
    if let ExplanationKind::Definition(definition) = &explanation.kind {
        let variants = definition
            .cases
            .iter()
            .map(|c| match c {
                Case::Symbol(s) => Ok(s.clone()),
                Case::Reserved => bail!("reserved case not yet supported"),
            })
            .collect::<Result<_>>()?;
        return Ok(Operand::Enum(EnumOperand { variants }));
    }

    let Notation::Variable(name) = &placeholder.notation else {
        bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        );
    };
    let class = match name.as_str() {
        "Xd" | "Xn" | "Xm" => RegisterClass::Gpr,
        "amount" => {
            let width = immediate_width(&explanation.encodedin, field_settings)?;
            return Ok(Operand::Immediate(ImmediateOperand { width }));
        }
        _ => bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        ),
    };
    Ok(Operand::Register(RegisterOperand { class }))
}

fn immediate_width(encodedin: &str, field_settings: &FieldSettings) -> Result<u8> {
    // Out of scope: compound encodedin expressions like `(a :: b)`
    // or slice notation `cmode[2:1]`.
    if !is_bare_identifier(encodedin) {
        bail!("unsupported encodedin expression: {encodedin}");
    }
    let setting = field_settings
        .fields
        .iter()
        .find(|fs| fs.field.name.as_deref() == Some(encodedin))
        .ok_or_else(|| anyhow::anyhow!("field `{encodedin}` not in field settings"))?;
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
