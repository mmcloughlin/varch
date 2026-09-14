//! Operand classification for instruction encodings.

use anyhow::{Context, Result, anyhow, bail};
use heck::{ToSnakeCase, ToUpperCamelCase};
use mra::spec::{
    Case, Explanation, ExplanationKind, FieldSettings, InstFormSect, Notation, Placeholder,
};

use crate::prose;

/// One operand of an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    /// The template's variable, such as `Xd` or `amount`.
    pub variable: String,
    pub kind: OperandKind,
    /// The single encoding field holding the value, if there is one.
    pub field: Option<String>,
}

/// The kind of an instruction operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperandKind {
    Register(RegisterOperand),
    Enum(EnumOperand),
    Immediate(ImmediateOperand),
    /// An immediate constrained to `0..=max` below the field's full
    /// width; decode rejects out-of-range values.
    BoundedImmediate(BoundedImmediate),
    /// An immediate split across several encoding fields, carried as
    /// a named struct.
    SplitImmediate(SplitImmediate),
    /// A width specifier: the `<R>` of a `<R><m>` register pair.
    WidthSelector,
}

/// A register operand classified by its register file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOperand {
    pub class: RegisterClass,
    /// Width of the register-index bit-field in the encoding.
    pub index_bits: u8,
}

/// The register file an operand draws from.
///
/// Width is not part of the classification: it is determined by the instruction
/// encoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterClass {
    /// General-purpose register, ZR-encoded at index 31.
    Gpr,
    /// General-purpose register, SP-encoded at index 31.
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

/// An immediate constrained to `0..=max`, narrower than its `width`-bit
/// field permits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundedImmediate {
    pub width: u8,
    pub max: u32,
}

/// A named struct type assembled from several encoding fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitImmediate {
    pub name: String,
    pub fields: Vec<SplitField>,
}

/// One field of a [`SplitImmediate`]: name and bit width.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitField {
    pub name: String,
    pub width: u8,
}

/// The operands of an encoding, in assembly-template order.
pub fn classify_encoding(
    inst_form_sect: &InstFormSect,
    encoding: &mra::spec::Encoding,
    field_settings: &FieldSettings,
) -> Result<Vec<Operand>> {
    let explanations = inst_form_sect.explanations_for(&encoding.name);
    encoding
        .asmtemplate
        .placeholders()
        .map(|placeholder| classify_operand(placeholder, &explanations, field_settings))
        .collect()
}

/// The operand an assembly-template placeholder stands for.
fn classify_operand(
    placeholder: &Placeholder,
    explanations: &[&Explanation],
    field_settings: &FieldSettings,
) -> Result<Operand> {
    let explanation = explanation_for(placeholder, explanations)?;
    let Notation::Variable(variable) = &placeholder.notation else {
        bail!("unexpected placeholder: {}", placeholder.notation);
    };
    Ok(Operand {
        variable: variable.clone(),
        kind: classify_kind(placeholder, explanation, field_settings)?,
        field: explanation
            .encodedin
            .as_ref()
            .and_then(|e| e.as_field())
            .map(str::to_string),
    })
}

/// The explanation of the operand a placeholder stands for.
fn explanation_for<'a>(
    placeholder: &Placeholder,
    explanations: &[&'a Explanation],
) -> Result<&'a Explanation> {
    let mut matches = explanations.iter().filter(|e| e.link == placeholder.link);
    let explanation = matches
        .next()
        .with_context(|| format!("no explanation for placeholder `{}`", placeholder.link))?;
    if matches.next().is_some() {
        bail!(
            "multiple explanations for placeholder `{}`",
            placeholder.link
        );
    }
    Ok(explanation)
}

/// Classify the operand identified by `placeholder` and its paired
/// `explanation`.
///
/// `field_settings` provides the bit-field widths used when deriving
/// register index widths and immediate widths from
/// `explanation.encodedin`.
fn classify_kind(
    placeholder: &Placeholder,
    explanation: &Explanation,
    field_settings: &FieldSettings,
) -> Result<OperandKind> {
    // Some placeholder links get curated handling that takes priority
    // over the notation-based classification below.
    if placeholder.link == "imm__bitmask" {
        return classify_logical_immediate(field_settings);
    }

    let Notation::Variable(name) = &placeholder.notation else {
        bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        );
    };
    match name.as_str() {
        // `<R>` is the width specifier of a `<R><m>` register pair.
        "R" => Ok(OperandKind::WidthSelector),
        "Xd" | "Xn" | "Xm" | "Xa" | "Wd" | "Wn" | "Wm" | "Wa" | "m" => {
            Ok(OperandKind::Register(RegisterOperand {
                class: RegisterClass::Gpr,
                index_bits: encoded_width(explanation, field_settings)?,
            }))
        }
        "Xd|SP" | "Xn|SP" | "Xm|SP" | "Wd|WSP" => Ok(OperandKind::Register(RegisterOperand {
            class: RegisterClass::GprSp,
            index_bits: encoded_width(explanation, field_settings)?,
        })),
        "amount" | "imm" => {
            let width = encoded_width(explanation, field_settings)?;
            match immediate_bound(explanation, width)? {
                Some(max) => Ok(OperandKind::BoundedImmediate(BoundedImmediate {
                    width,
                    max,
                })),
                None => Ok(OperandKind::Immediate(ImmediateOperand { width })),
            }
        }
        // Enumerable fields (shift, extend, ...) carry a value-table
        // definition rather than a known register or immediate name.
        _ => classify_enum(placeholder, explanation),
    }
}

/// Classify an enumerable field from its value-table definition.
fn classify_enum(placeholder: &Placeholder, explanation: &Explanation) -> Result<OperandKind> {
    let ExplanationKind::Definition(definition) = &explanation.kind else {
        bail!(
            "unrecognised asmtemplate placeholder: {}",
            placeholder.notation
        );
    };
    // Reserved cases mark bit patterns that decode to UNDEFINED; they
    // are not valid IR values and are dropped from the variant list.
    let variants = definition
        .cases
        .iter()
        .filter_map(|c| match c {
            Case::Symbol(s) => Some(sanitize_variant_ident(s)),
            // Heuristic: take the last of the alternative spellings.
            Case::Alternatives(spellings) => spellings.last().map(|s| sanitize_variant_ident(s)),
            Case::Reserved => None,
        })
        .collect();
    Ok(OperandKind::Enum(EnumOperand { variants }))
}

/// Classify the logical (bitmask) immediate. A variable `N` field
/// selects the 64-bit form; a fixed `N`, the 32-bit form.
fn classify_logical_immediate(field_settings: &FieldSettings) -> Result<OperandKind> {
    let n_variable = match field_settings.field("N") {
        Some(n) => !n.setting.pattern()?.concrete(),
        None => false,
    };
    if n_variable {
        classify_split_immediate("LogicalImmediate64", &["N", "immr", "imms"], field_settings)
    } else {
        classify_split_immediate("LogicalImmediate32", &["immr", "imms"], field_settings)
    }
}

/// Build a [`SplitImmediate`] from the named encoding fields it
/// spans, taking each field's width from the regdiagram. Bails if a
/// spanned field is absent or not variable.
fn classify_split_immediate(
    name: &str,
    field_names: &[&str],
    field_settings: &FieldSettings,
) -> Result<OperandKind> {
    let mut fields = Vec::with_capacity(field_names.len());
    for &field_name in field_names {
        let setting = field_settings.field(field_name).ok_or_else(|| {
            anyhow!("split immediate `{name}`: encoding has no `{field_name}` field")
        })?;
        if setting.setting.pattern()?.concrete() {
            bail!("split immediate `{name}`: expected field `{field_name}` to be variable");
        }
        let width = setting.setting.width().try_into()?;
        fields.push(SplitField {
            name: field_name.to_snake_case(),
            width,
        });
    }
    Ok(OperandKind::SplitImmediate(SplitImmediate {
        name: name.to_string(),
        fields,
    }))
}

fn encoded_width(explanation: &Explanation, field_settings: &FieldSettings) -> Result<u8> {
    explanation
        .encodedin
        .as_ref()
        .ok_or_else(|| anyhow!("explanation `{}` has no encodedin", explanation.link))?
        .width(field_settings)
}

/// The inclusive maximum an immediate is constrained to, if any.
///
/// Read from the operand's account prose: `None` when it states no range
/// or the range spans the field's full width (no constraint); bails when
/// the minimum is nonzero or the maximum exceeds the field capacity -- a
/// range the refined IR field cannot represent.
fn immediate_bound(explanation: &Explanation, width: u8) -> Result<Option<u32>> {
    let ExplanationKind::Account(account) = &explanation.kind else {
        return Ok(None);
    };
    let Some(range) = prose::parse(&account.prose.text())
        .with_context(|| format!("immediate `{}`", explanation.link))?
        .range()
    else {
        return Ok(None);
    };
    if range.min != 0 {
        bail!(
            "immediate `{}` has nonzero range minimum {}",
            explanation.link,
            range.min
        );
    }
    let limit = (1u64 << width) - 1;
    if u64::from(range.max) > limit {
        bail!(
            "immediate `{}` range maximum {} exceeds {width}-bit field capacity {limit}",
            explanation.link,
            range.max
        );
    }
    // A range covering the full field is no constraint; keep raw bits.
    if u64::from(range.max) == limit {
        return Ok(None);
    }
    Ok(Some(range.max))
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
