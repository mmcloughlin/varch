//! Classification of an instruction encoding: its operands, the layout
//! of its word, and what fills each field.

use std::collections::BTreeSet;
use std::slice;

use anyhow::{Context, Result, bail};
use heck::{ToSnakeCase, ToUpperCamelCase};
use isaspec::{Encoding, Primitive, Segment};
use mra::encodedin::EncodedIn;
use mra::spec::{
    CaseSymbol, Explanation, ExplanationKind, FieldSetting, FieldSettings, InstFormSect, Notation,
    Placeholder, Symbol,
};

use crate::convert::setting_pattern;
use crate::prose;

/// One operand of an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    /// The template's symbol, such as `<Xd>` or `<amount>`.
    pub symbol: Symbol,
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

impl RegisterClass {
    /// The name of the IR type a register of the class takes.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Gpr => "Gpr",
            Self::GprSp => "GprSp",
        }
    }
}

/// A value from a fixed variant list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumOperand {
    /// The name of the type the variants belong to.
    pub type_name: String,
    pub variants: Vec<EnumVariant>,
    pub field: String,
}

/// One variant and the field value that encodes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    pub ident: String,
    pub value: u32,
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
    /// The name of the struct type the parts belong to.
    pub type_name: String,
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

    /// The name of the operand's IR field.
    pub fn ir_name(&self) -> String {
        // Heuristic: the first spelling, lowercased.
        self.symbol.first_alternative().to_ascii_lowercase()
    }

    /// The maximum the operand's value is bounded to.
    pub fn bound(&self) -> Option<u32> {
        match &self.kind {
            OperandKind::Immediate(ImmediateOperand { bound, .. }) => *bound,
            _ => None,
        }
    }
}

/// The IR name of one part of a split immediate.
pub(crate) fn part_name(field: &str) -> String {
    field.to_snake_case()
}

/// One encoding, classified.
#[derive(Debug)]
pub struct Classification {
    /// One per IR field, in assembly-template order.
    pub operands: Vec<Operand>,
    /// The instruction word's layout.
    pub layout: Encoding,
    /// One per encoding field, most significant first.
    pub fields: Vec<EncodingField>,
}

/// One field of the encoding, and what fills it.
#[derive(Debug)]
pub struct EncodingField {
    pub name: String,
    pub source: Source,
}

/// How an encoding field relates to the IR.
#[derive(Debug)]
pub enum Source {
    /// The IR field, whole.
    Direct(String),
    /// The IR field, through the mapping of its type.
    Mapped(Mapped),
    /// One part of a split IR field.
    Part(String),
    /// No operand occupies the field: the encoder writes its recommended
    /// value.
    Recommended,
}

/// An IR field and the type whose mapping it goes through.
#[derive(Debug)]
pub struct Mapped {
    pub type_name: String,
    pub ir: String,
}

/// The operands of an encoding, its word's layout, and how the two
/// correspond.
pub fn classify_encoding(
    inst_form_sect: &InstFormSect,
    encoding: &mra::spec::Encoding,
    field_settings: &FieldSettings,
) -> Result<Classification> {
    Classifier::new(inst_form_sect, encoding, field_settings).classify()
}

/// One encoding, and what its operands are classified against.
struct Classifier<'a> {
    encoding: &'a mra::spec::Encoding,
    field_settings: &'a FieldSettings,
    explanations: Vec<&'a Explanation>,
    /// The id of the instruction form the encoding belongs to.
    form_id: &'a str,
}

impl<'a> Classifier<'a> {
    /// A classifier for `encoding` of the form `inst_form_sect`.
    fn new(
        inst_form_sect: &'a InstFormSect,
        encoding: &'a mra::spec::Encoding,
        field_settings: &'a FieldSettings,
    ) -> Self {
        Self {
            encoding,
            field_settings,
            explanations: inst_form_sect.explanations_for(&encoding.name),
            form_id: &inst_form_sect.id,
        }
    }

    /// The encoding classified.
    fn classify(&self) -> Result<Classification> {
        let operands = self.operands()?;
        let layout = self.layout(&operands)?;
        let fields = correspondence(&layout, &operands)?;
        Ok(Classification {
            operands,
            layout,
            fields,
        })
    }

    /// The operands the assembly template names, in its order.
    fn operands(&self) -> Result<Vec<Operand>> {
        self.encoding
            .asmtemplate
            .placeholders()
            .filter_map(|placeholder| self.operand(placeholder).transpose())
            .collect()
    }

    /// The instruction word's layout.
    fn layout(&self, operands: &[Operand]) -> Result<Encoding> {
        let segments = self
            .field_settings
            .fields
            .iter()
            .map(|field_setting| field_segment(field_setting, operands))
            .collect::<Result<_>>()?;
        Ok(Encoding { segments })
    }

    /// The operand a placeholder stands for.
    fn operand(&self, placeholder: &Placeholder) -> Result<Option<Operand>> {
        // Find the placeholder's explanation and its symbol.
        let explanation = self.explanation(placeholder)?;
        let Notation::Symbol(symbol) = &placeholder.notation else {
            bail!("unexpected placeholder: {}", placeholder.notation);
        };

        // Skip a width specifier.
        if symbol.name() == "R" {
            return Ok(None);
        }

        // Classify from the curated link or the encoding expression.
        let encodedin = explanation.encodedin.as_ref().with_context(|| {
            format!(
                "operand `{}` is not encoded in the word",
                placeholder.notation
            )
        })?;
        let kind = if placeholder.link == "imm__bitmask" {
            self.logical_immediate(placeholder, encodedin)?
        } else {
            let field = self.encoded_field(placeholder, encodedin)?;
            self.kind(symbol.name(), explanation, field)
                .with_context(|| format!("operand `{}`", placeholder.notation))?
        };
        Ok(Some(Operand {
            symbol: symbol.clone(),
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
    fn encoded_field(&self, placeholder: &Placeholder, encodedin: &EncodedIn) -> Result<String> {
        // Read the expression as one whole field.
        let Some(field) = encodedin.as_field() else {
            bail!(
                "operand `{}` is encoded in `{encodedin}`, which is not yet supported",
                placeholder.notation
            );
        };

        // Check the encoding leaves it free.
        self.free_field(field)
            .with_context(|| format!("operand `{}`", placeholder.notation))?;
        Ok(field.to_string())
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

    fn kind(&self, symbol: &str, explanation: &Explanation, field: String) -> Result<OperandKind> {
        match symbol {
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
            _ => self.enum_operand(explanation, field),
        }
    }

    /// An enumerable operand from its value-table definition.
    fn enum_operand(&self, explanation: &Explanation, field: String) -> Result<OperandKind> {
        let ExplanationKind::Definition(definition) = &explanation.kind else {
            bail!("not explained by a value table");
        };

        // Check the table is keyed on the operand's field.
        if definition.fields != [field.as_str()] {
            let keyed: Vec<String> = definition
                .fields
                .iter()
                .map(|name| format!("`{name}`"))
                .collect();
            bail!(
                "value table is keyed on {}, not `{field}`",
                keyed.join(" and ")
            );
        }
        let width = self.free_field(&field)?.setting.width();

        // Read each row as a variant with its value.
        let mut variants = Vec::new();
        let mut values = BTreeSet::new();
        for case in &definition.cases {
            let [pattern] = case.patterns.as_slice() else {
                unreachable!("a row has one pattern per keyed field");
            };
            if !pattern.concrete() {
                bail!("pattern `{pattern}` is not concrete");
            }
            if pattern.bits.len() != width {
                bail!("pattern `{pattern}` is not the {width} bits of `{field}`");
            }
            if !values.insert(pattern.value()) {
                bail!("pattern `{pattern}` appears twice");
            }
            // A reserved row is not a valid IR value and has no variant.
            if let Some(ident) = variant_ident(&case.symbol)? {
                variants.push(EnumVariant {
                    ident,
                    value: pattern.value(),
                });
            }
        }
        Ok(OperandKind::Enum(EnumOperand {
            type_name: format!("{}Op", self.form_id.to_upper_camel_case()),
            variants,
            field,
        }))
    }

    /// The logical (bitmask) immediate.
    ///
    /// Its encoding expression omits `N`. A variable `N` in the register
    /// diagram selects the 64-bit form.
    fn logical_immediate(
        &self,
        placeholder: &Placeholder,
        encodedin: &EncodedIn,
    ) -> Result<OperandKind> {
        // Check the curated override is still needed.
        if encodedin.to_string() != "(imms :: immr)" {
            bail!(
                "operand `{}` is encoded in `{encodedin}`, not `(imms :: immr)`; the curated override needs revisiting",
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
            type_name: name.to_string(),
            fields: fields.iter().map(ToString::to_string).collect(),
        }))
    }

    /// The inclusive maximum the account bounds an immediate to.
    fn immediate_bound(&self, explanation: &Explanation, field: &str) -> Result<Option<u32>> {
        // Read the range the account states, if any.
        let ExplanationKind::Account(account) = &explanation.kind else {
            return Ok(None);
        };
        let Some(range) = prose::parse(&account.prose.text())?.range() else {
            return Ok(None);
        };
        if range.min != 0 {
            bail!("range minimum is {}, not 0", range.min);
        }

        // Compare it with what the field can hold.
        let width: u8 = self.free_field(field)?.setting.width().try_into()?;
        let limit = (1u64 << width) - 1;
        if u64::from(range.max) > limit {
            bail!(
                "range maximum {} exceeds the {limit} a {width}-bit field holds",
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

/// The named segment of a layout.
pub(crate) fn segment<'a>(layout: &'a Encoding, field: &str) -> Result<&'a Segment> {
    layout
        .segment(field)
        .with_context(|| format!("no segment named `{field}`"))
}

/// The run of bits one encoding field occupies.
fn field_segment(field_setting: &FieldSetting, operands: &[Operand]) -> Result<Segment> {
    let name = field_setting.field.name.as_deref();
    let value = setting_pattern(&field_setting.setting)
        .with_context(|| format!("field `{}`", name.unwrap_or("<unnamed>")))?;
    let bound = name.and_then(|name| field_bound(operands, name));
    let declared_ty = bound.map(|max| Primitive::bounded(value.width(), max));
    Ok(Segment {
        lsb: field_setting
            .field
            .shift()
            .context("field position")?
            .try_into()?,
        name: name.map(str::to_string),
        value,
        declared_ty,
    })
}

/// The maximum the operand occupying the named field is bounded to.
fn field_bound(operands: &[Operand], field: &str) -> Option<u32> {
    operands
        .iter()
        .find(|operand| operand.occupies(field))
        .and_then(Operand::bound)
}

/// What fills each field of the encoding, most significant first.
///
/// Every field the encoding varies is accounted for: the one operand
/// occupying it, or the value an encoder writes where none does.
fn correspondence(layout: &Encoding, operands: &[Operand]) -> Result<Vec<EncodingField>> {
    let mut fields = Vec::new();
    for segment in layout.variable_named_segments() {
        let field = segment
            .name
            .as_deref()
            .expect("a variable named segment has a name");
        let occupants: Vec<&Operand> = operands
            .iter()
            .filter(|operand| operand.occupies(field))
            .collect();
        let source = match occupants.as_slice() {
            [operand] => operand_source(operand, field),
            [] => unoccupied_source(field, segment)?,
            _ => {
                let names: Vec<String> = occupants
                    .iter()
                    .map(|operand| format!("`{}`", operand.symbol))
                    .collect();
                bail!("field `{field}` is occupied by {}", names.join(" and "));
            }
        };
        fields.push(EncodingField {
            name: field.to_string(),
            source,
        });
    }
    Ok(fields)
}

/// How the field an operand occupies reads it.
fn operand_source(operand: &Operand, field: &str) -> Source {
    let ir = operand.ir_name();
    match &operand.kind {
        OperandKind::Register(register) => Source::Mapped(Mapped {
            type_name: register.class.type_name().to_string(),
            ir,
        }),
        OperandKind::Enum(enumerable) => Source::Mapped(Mapped {
            type_name: enumerable.type_name.clone(),
            ir,
        }),
        OperandKind::Immediate(_) => Source::Direct(ir),
        OperandKind::SplitImmediate(_) => Source::Part(part_name(field)),
    }
}

/// What fills a field no operand occupies.
///
/// A free field with no occupant has no value on encode, and is an
/// error. A wholly should-be field takes the value an encoder writes; a
/// decoder accepts any value there.
fn unoccupied_source(field: &str, segment: &Segment) -> Result<Source> {
    if segment.value.has_unconstrained_bit() {
        bail!("field `{field}` is free and no operand occupies it");
    }
    if segment.value.recommended().is_none() {
        bail!(
            "field `{field}` is `{}`, which no operand occupies and is not wholly should-be",
            segment.value
        );
    }
    Ok(Source::Recommended)
}

/// The identifier for a row's symbol, none for a reserved row.
fn variant_ident(symbol: &CaseSymbol) -> Result<Option<String>> {
    let spelling = match symbol {
        CaseSymbol::Reserved => return Ok(None),
        CaseSymbol::Symbol(spelling) => spelling,
        // Heuristic: take the last of the alternative spellings.
        CaseSymbol::Alternatives(spellings) => spellings.last().expect("two or more spellings"),
    };
    Ok(Some(sanitize_variant_ident(spelling)?))
}

/// Normalise a raw valuetable symbol to an UpperCamelCase Rust
/// identifier. Examples: `"LSL"` -> `"Lsl"`, `"LSL #12"` ->
/// `"Lsl12"`.
fn sanitize_variant_ident(symbol: &str) -> Result<String> {
    let ident = symbol.to_upper_camel_case();
    if !ident.starts_with(|c: char| c.is_ascii_alphabetic()) {
        bail!("value-table symbol `{symbol}` does not normalise to an identifier");
    }
    Ok(ident)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_variant_ident_examples() {
        assert_eq!(sanitize_variant_ident("LSL").unwrap(), "Lsl");
        assert_eq!(sanitize_variant_ident("LSR").unwrap(), "Lsr");
        assert_eq!(sanitize_variant_ident("ASR").unwrap(), "Asr");
        assert_eq!(sanitize_variant_ident("ROR").unwrap(), "Ror");
        assert_eq!(sanitize_variant_ident("LSL #0").unwrap(), "Lsl0");
        assert_eq!(sanitize_variant_ident("LSL #12").unwrap(), "Lsl12");
    }
}
