//! Operand classification for instruction encodings.

use std::slice;

use anyhow::{Context, Result, bail};
use heck::ToUpperCamelCase;
use mra::encodedin::{EncodedIn, Part};
use mra::spec::{
    Case, Explanation, ExplanationKind, FieldSetting, FieldSettings, InstFormSect, Notation,
    Placeholder,
};

use crate::convert::setting_pattern;
use crate::prose;

/// One operand of an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    /// The template's variable, such as `Xd` or `amount`.
    pub variable: String,
    pub kind: OperandKind,
}

/// The kind of an operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OperandKind {
    Register(RegisterOperand),
    Enum(EnumOperand),
    Immediate(ImmediateOperand),
    SplitImmediate(SplitImmediate),
}

/// A register index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterOperand {
    pub class: RegisterClass,
    pub field: String,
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

/// A value from a fixed variant list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumOperand {
    pub variants: Vec<String>,
    pub field: String,
}

/// An immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateOperand {
    pub field: String,
    /// The inclusive maximum the account states below the field's full
    /// width.
    pub bound: Option<u32>,
}

/// A struct with one number per field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitImmediate {
    pub name: String,
    pub fields: Vec<String>,
}

impl Operand {
    /// The encoding fields the operand occupies.
    pub fn fields(&self) -> &[String] {
        match &self.kind {
            OperandKind::Register(RegisterOperand { field, .. })
            | OperandKind::Enum(EnumOperand { field, .. })
            | OperandKind::Immediate(ImmediateOperand { field, .. }) => slice::from_ref(field),
            OperandKind::SplitImmediate(SplitImmediate { fields, .. }) => fields,
        }
    }

    /// Reports whether the operand occupies the named field.
    pub fn occupies(&self, field: &str) -> bool {
        self.fields().iter().any(|occupied| occupied == field)
    }

    /// The maximum the operand's value is bounded to.
    pub fn bound(&self) -> Option<u32> {
        match &self.kind {
            OperandKind::Immediate(ImmediateOperand { bound, .. }) => *bound,
            _ => None,
        }
    }
}

/// The operands of an encoding in assembly-template order.
///
/// Each field the encoding leaves free is occupied by exactly one operand.
pub fn classify_encoding(
    inst_form_sect: &InstFormSect,
    encoding: &mra::spec::Encoding,
    field_settings: &FieldSettings,
) -> Result<Vec<Operand>> {
    let classifier = Classifier {
        field_settings,
        explanations: inst_form_sect.explanations_for(&encoding.name),
    };
    let operands = encoding
        .asmtemplate
        .placeholders()
        .filter_map(|placeholder| classifier.operand(placeholder).transpose())
        .collect::<Result<Vec<_>>>()?;
    classifier.check_fields_partitioned(&operands)?;
    Ok(operands)
}

/// What an encoding's operands are classified against.
struct Classifier<'a> {
    field_settings: &'a FieldSettings,
    explanations: Vec<&'a Explanation>,
}

impl Classifier<'_> {
    /// The operand a placeholder stands for.
    fn operand(&self, placeholder: &Placeholder) -> Result<Option<Operand>> {
        // Find the placeholder's explanation and its variable.
        let explanation = self.explanation(placeholder)?;
        let Notation::Variable(variable) = &placeholder.notation else {
            bail!("unexpected placeholder: {}", placeholder.notation);
        };

        // Skip a width specifier.
        if variable == "R" {
            return Ok(None);
        }

        // Classify from the curated link or the encoding expression.
        let kind = if placeholder.link == "imm__bitmask" {
            self.logical_immediate(placeholder, explanation)?
        } else {
            let field = self.encoded_field(placeholder, explanation)?;
            self.kind(variable, explanation, field)?
        };
        Ok(Some(Operand {
            variable: variable.clone(),
            kind,
        }))
    }

    /// The explanation a placeholder links to.
    fn explanation(&self, placeholder: &Placeholder) -> Result<&Explanation> {
        let mut matches = self
            .explanations
            .iter()
            .filter(|e| e.link == placeholder.link);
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

    /// The field an operand's encoding expression names.
    fn encoded_field(
        &self,
        placeholder: &Placeholder,
        explanation: &Explanation,
    ) -> Result<String> {
        // Read the expression as one whole field.
        let encodedin = encodedin(placeholder, explanation)?;
        let EncodedIn::Part(Part::Ident(field)) = encodedin else {
            bail!(
                "operand `{}` is encoded in `{encodedin}`, which is not yet supported",
                placeholder.notation
            );
        };

        // Check the encoding leaves it free.
        self.free_field(field)
            .with_context(|| format!("operand `{}`", placeholder.notation))?;
        Ok(field.clone())
    }

    /// The setting of a field the encoding leaves unconstrained.
    fn free_field(&self, name: &str) -> Result<&FieldSetting> {
        let setting = self
            .field_settings
            .field(name)
            .with_context(|| format!("field `{name}` is not in the register diagram"))?;
        let pattern =
            setting_pattern(&setting.setting).with_context(|| format!("field `{name}`"))?;
        if !pattern.is_unconstrained() {
            bail!("field `{name}` is `{pattern}`, which the encoding does not leave wholly free");
        }
        Ok(setting)
    }

    /// Check that the operands occupy each field with a free bit exactly
    /// once.
    ///
    /// A field no operand occupies has no value on encode; one occupied
    /// twice has two.
    fn check_fields_partitioned(&self, operands: &[Operand]) -> Result<()> {
        for setting in &self.field_settings.fields {
            // Skip unnamed and wholly fixed fields.
            let Some(name) = setting.field.name.as_deref() else {
                continue;
            };
            let pattern =
                setting_pattern(&setting.setting).with_context(|| format!("field `{name}`"))?;
            if !pattern.has_unconstrained_bit() {
                continue;
            }

            // Count the operands occupying the field.
            let occupants: Vec<String> = operands
                .iter()
                .filter(|operand| operand.occupies(name))
                .map(|operand| format!("`<{}>`", operand.variable))
                .collect();
            match occupants.as_slice() {
                [_] => {}
                [] => bail!("field `{name}` is free and no operand occupies it"),
                _ => bail!("field `{name}` is occupied by {}", occupants.join(" and ")),
            }
        }
        Ok(())
    }

    fn kind(
        &self,
        variable: &str,
        explanation: &Explanation,
        field: String,
    ) -> Result<OperandKind> {
        match variable {
            "Xd" | "Xn" | "Xm" | "Xa" | "Wd" | "Wn" | "Wm" | "Wa" | "m" => {
                Ok(OperandKind::Register(RegisterOperand {
                    class: RegisterClass::Gpr,
                    field,
                }))
            }
            "Xd|SP" | "Xn|SP" | "Xm|SP" | "Wd|WSP" => Ok(OperandKind::Register(RegisterOperand {
                class: RegisterClass::GprSp,
                field,
            })),
            "amount" | "imm" => Ok(OperandKind::Immediate(ImmediateOperand {
                bound: self.immediate_bound(explanation, &field)?,
                field,
            })),
            // Everything else is explained by a value table.
            _ => enum_operand(variable, explanation, field),
        }
    }

    /// The logical (bitmask) immediate.
    ///
    /// Its encoding expression omits `N`. A variable `N` in the register
    /// diagram selects the 64-bit form.
    fn logical_immediate(
        &self,
        placeholder: &Placeholder,
        explanation: &Explanation,
    ) -> Result<OperandKind> {
        // Check the expression is the two fields the curation assumes.
        let encodedin = encodedin(placeholder, explanation)?;
        if encodedin.to_string() != "(imms :: immr)" {
            bail!(
                "operand `{}` is encoded in `{encodedin}`, not `(imms :: immr)`; its curated fields are stale",
                placeholder.notation
            );
        }

        // Select the form by `N`.
        let n_variable = match self.field_settings.field("N") {
            Some(n) => !n.setting.pattern()?.concrete(),
            None => false,
        };
        let (name, fields): (&str, &[&str]) = if n_variable {
            ("LogicalImmediate64", &["N", "immr", "imms"])
        } else {
            ("LogicalImmediate32", &["immr", "imms"])
        };

        // Check the fields are free.
        for field in fields {
            self.free_field(field)
                .with_context(|| format!("split immediate `{name}`"))?;
        }
        Ok(OperandKind::SplitImmediate(SplitImmediate {
            name: name.to_string(),
            fields: fields.iter().map(ToString::to_string).collect(),
        }))
    }

    /// The inclusive maximum the account bounds an immediate to.
    fn immediate_bound(&self, explanation: &Explanation, field: &str) -> Result<Option<u32>> {
        // Read the range the account states, if any.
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

        // Compare it with what the field can hold.
        let width: u8 = self.free_field(field)?.setting.width().try_into()?;
        let limit = (1u64 << width) - 1;
        if u64::from(range.max) > limit {
            bail!(
                "immediate `{}` range maximum {} exceeds {width}-bit field capacity {limit}",
                explanation.link,
                range.max
            );
        }

        // Drop a range covering the whole field.
        if u64::from(range.max) == limit {
            return Ok(None);
        }
        Ok(Some(range.max))
    }
}

/// The expression saying where in the word an operand is encoded.
fn encodedin<'e>(placeholder: &Placeholder, explanation: &'e Explanation) -> Result<&'e EncodedIn> {
    explanation.encodedin.as_ref().with_context(|| {
        format!(
            "operand `{}` is not encoded in the word",
            placeholder.notation
        )
    })
}

/// An enumerable operand from its value-table definition.
fn enum_operand(variable: &str, explanation: &Explanation, field: String) -> Result<OperandKind> {
    let ExplanationKind::Definition(definition) = &explanation.kind else {
        bail!("unrecognised asmtemplate placeholder: <{variable}>");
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
    Ok(OperandKind::Enum(EnumOperand { variants, field }))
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
