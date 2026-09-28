//! Classification of MRA encodings.
//!
//! The specification and its mappings are both built from a
//! classification.

use std::collections::BTreeSet;
use std::slice;

use anyhow::{Context, bail};
use heck::{ToSnakeCase, ToUpperCamelCase};
use isaspec::{BitPattern, Bounded, Encoding, Primitive, SegmentType};
use mra::encodedin::EncodedIn;
use mra::spec::{
    Account, CaseSymbol, Definition, Explanation, ExplanationKind, FieldSetting, FieldSettings,
    InstFormSect, Notation, Placeholder, Symbol,
};

use crate::convert::setting_pattern;
use crate::prose;
use crate::support::{Reason, Shape, Unsupported};

/// One operand of an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    /// The assembly template's symbol for the operand.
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
    /// The values the assembly programmer may write.
    pub values: Primitive,
}

/// A struct grouping the parts of a split immediate.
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
}

/// The IR name of the split-immediate part occupying `field`.
pub(crate) fn part_name(field: &str) -> String {
    field.to_snake_case()
}

/// A classified encoding.
#[derive(Debug)]
pub struct Classification {
    /// The encoding's name, such as `ADD_64_addsub_shift`.
    pub name: String,
    /// The operands in assembly-template order.
    pub operands: Vec<Operand>,
    /// One per box of the register diagram, most significant first.
    pub segments: Vec<Segment>,
}

impl Classification {
    /// The word's layout: each segment as the format states it.
    pub fn layout(&self) -> Encoding {
        Encoding {
            segments: self.segments.iter().map(Segment::layout).collect(),
        }
    }

    /// The fields the encoding varies, most significant first.
    pub fn fields(&self) -> impl Iterator<Item = &EncodingField> {
        self.segments.iter().filter_map(Segment::as_field)
    }

    /// The field named `name`, if the encoding varies it.
    pub fn field(&self, name: &str) -> Option<&EncodingField> {
        self.fields().find(|field| field.name == name)
    }
}

/// A classified segment of the instruction word.
#[derive(Debug)]
pub enum Segment {
    /// A segment the encoding varies.
    Field(EncodingField),
    /// A segment the encoding pins.
    Fixed(isaspec::Segment),
}

impl Segment {
    /// The segment as the format states it.
    fn layout(&self) -> isaspec::Segment {
        match self {
            Self::Field(field) => isaspec::Segment {
                lsb: field.lsb,
                name: Some(field.name.clone()),
                value: field.value.clone(),
                declared_ty: field.source.bound().cloned().map(SegmentType::from),
            },
            Self::Fixed(segment) => segment.clone(),
        }
    }

    /// The field of a segment the encoding varies.
    fn as_field(&self) -> Option<&EncodingField> {
        match self {
            Self::Field(field) => Some(field),
            Self::Fixed(_) => None,
        }
    }
}

/// A field the encoding varies.
///
/// Its bits are all free or all should-be.
#[derive(Debug)]
pub struct EncodingField {
    pub name: String,
    /// LSB-based position of the field's least-significant bit.
    pub lsb: u8,
    /// MSB-first bit pattern. Its width is the field's.
    pub value: BitPattern,
    pub source: Source,
}

/// The source of an encoding field's value.
#[derive(Debug)]
pub enum Source {
    /// An IR field taken directly.
    Direct(Direct),
    /// An IR field encoded by a mapping.
    Mapped(Mapped),
    /// One part of a split IR field.
    Part(String),
    /// The field's recommended value according to should-be bits.
    Recommended,
}

impl Source {
    /// The bound the source places on its field.
    ///
    /// Only a value the field holds unchanged places one.
    fn bound(&self) -> Option<&Bounded> {
        match self {
            Self::Direct(Direct { bound, .. }) => bound.as_ref(),
            Self::Mapped(_) | Self::Part(_) | Self::Recommended => None,
        }
    }
}

/// An IR field the encoding field holds unchanged.
#[derive(Debug)]
pub struct Direct {
    pub ir: String,
    /// The bound the value places on its field.
    ///
    /// Absent where the value takes every pattern of the field.
    pub bound: Option<Bounded>,
}

/// An IR field and the mapping that encodes it.
#[derive(Debug)]
pub struct Mapped {
    pub ir: String,
    pub callee: Callee,
}

/// The mapping between an IR field and its encoding field.
#[derive(Debug)]
pub enum Callee {
    /// The mapping of the named IR type.
    Type(String),
    /// Division by the values' stride.
    Scale(u32),
    /// The field's signed cast, times the values' stride.
    Signed(u32),
}

/// The outcome of classifying one encoding.
#[derive(Debug)]
pub enum Outcome {
    Classified(Classification),
    Unsupported(Unsupported),
}

impl Outcome {
    /// The classification, if any.
    pub fn as_classification(&self) -> Option<&Classification> {
        match self {
            Outcome::Classified(classification) => Some(classification),
            Outcome::Unsupported(_) => None,
        }
    }

    /// The unsupported operand, if any.
    pub fn as_unsupported(&self) -> Option<&Unsupported> {
        match self {
            Outcome::Classified(_) => None,
            Outcome::Unsupported(unsupported) => Some(unsupported),
        }
    }
}

/// Classify `encoding`'s operands and the segments of its word.
///
/// An encoding in a shape classification does not support is an outcome.
/// An error is a defensive check the MRA fails.
pub fn classify_encoding(
    inst_form_sect: &InstFormSect,
    encoding: &mra::spec::Encoding,
    field_settings: &FieldSettings,
) -> anyhow::Result<Outcome> {
    Classifier::new(inst_form_sect, encoding, field_settings).classify()
}

/// Why an operand could not be classified.
#[derive(Debug)]
enum Error {
    /// A shape classification does not support, met in the operand being
    /// classified.
    Unsupported(Reason),
    /// A defensive check the MRA fails.
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Error {
    fn from(error: anyhow::Error) -> Error {
        Error::Failed(error)
    }
}

type Result<T> = std::result::Result<T, Error>;

/// Return an unsupported shape from the enclosing function.
macro_rules! unsupported {
    ($shape:expr, $($arg:tt)*) => {
        return ::std::result::Result::Err(Error::Unsupported(Reason {
            shape: $shape,
            detail: ::std::format!($($arg)*),
        }))
    };
}

/// Return a failed defensive check from the enclosing function.
macro_rules! fail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err(Error::Failed(::anyhow::anyhow!($($arg)*)))
    };
}

/// A classifier for determining an encoding's operands and their correspondence
/// to the IR.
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

    /// The encoding's classification, or its unsupported operand.
    fn classify(&self) -> anyhow::Result<Outcome> {
        // Classify the operands in the order the assembly template names them.
        let mut operands = Vec::new();
        for placeholder in self.encoding.asmtemplate.placeholders() {
            match self.operand(placeholder) {
                Ok(operand) => operands.extend(operand),
                Err(Error::Unsupported(reason)) => {
                    return Ok(Outcome::Unsupported(Unsupported {
                        operand: placeholder.notation.clone(),
                        reason,
                    }));
                }
                Err(Error::Failed(error)) => {
                    return Err(error.context(format!("operand `{}`", placeholder.notation)));
                }
            }
        }

        // Classify the segments of the word.
        let segments = self.segments(&operands)?;
        Ok(Outcome::Classified(Classification {
            name: self.encoding.name.clone(),
            operands,
            segments,
        }))
    }

    /// The instruction word's segments, most significant first.
    fn segments(&self, operands: &[Operand]) -> anyhow::Result<Vec<Segment>> {
        self.field_settings
            .fields
            .iter()
            .map(|field_setting| classify_segment(field_setting, operands))
            .collect()
    }

    /// The operand a placeholder stands for.
    fn operand(&self, placeholder: &Placeholder) -> Result<Option<Operand>> {
        // Find the placeholder's explanation and its symbol.
        let explanation = self.explanation(placeholder)?;
        let Notation::Symbol(symbol) = &placeholder.notation else {
            unsupported!(Shape::Placeholder, "literal text");
        };

        // Skip a width specifier.
        if symbol.name() == "R" {
            return Ok(None);
        }

        // Classify from the curated link or the encoding expression.
        let Some(encodedin) = explanation.encodedin.as_ref() else {
            unsupported!(Shape::Unencoded, "not encoded in the word");
        };
        let kind = if placeholder.link == "imm__bitmask" {
            self.logical_immediate(encodedin)?
        } else {
            let field = self.encoded_field(encodedin)?;
            self.kind(symbol.name(), explanation, field)?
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
        let Some(explanation) = matches.next() else {
            fail!("no explanation for placeholder `{}`", placeholder.link);
        };
        if matches.next().is_some() {
            fail!(
                "multiple explanations for placeholder `{}`",
                placeholder.link
            );
        }
        Ok(explanation)
    }

    /// The field an operand's encoding expression names.
    fn encoded_field(&self, encodedin: &EncodedIn) -> Result<String> {
        // Read the expression as one whole field.
        let Some(field) = encodedin.as_field() else {
            unsupported!(Shape::FieldExpression, "encoded in `{encodedin}`");
        };

        // Check the encoding leaves it free.
        self.free_field(field)?;
        Ok(field.to_string())
    }

    /// The setting of a field the encoding leaves unconstrained.
    fn free_field(&self, name: &str) -> Result<&FieldSetting> {
        let Some(setting) = self.field_settings.field(name) else {
            fail!("field `{name}` is not in the register diagram");
        };
        let pattern = match setting_pattern(&setting.setting) {
            Ok(pattern) => pattern,
            Err(error) => unsupported!(Shape::UnconvertedSetting, "field `{name}`: {error}"),
        };
        if !pattern.is_unconstrained() {
            unsupported!(Shape::PartlyFixedField, "field `{name}` is `{pattern}`");
        }
        Ok(setting)
    }

    fn kind(&self, symbol: &str, explanation: &Explanation, field: String) -> Result<OperandKind> {
        match &explanation.kind {
            ExplanationKind::Definition(definition) => self.enum_operand(definition, field),
            ExplanationKind::Account(account) => match symbol {
                "Xd" | "Xn" | "Xm" | "Xa" | "Xt" | "Wd" | "Wn" | "Wm" | "Wa" | "Wt" | "m" => {
                    Ok(OperandKind::Register(RegisterOperand {
                        class: RegisterClass::Gpr,
                        field,
                    }))
                }
                "Xd|SP" | "Xn|SP" | "Xm|SP" | "Wd|WSP" => {
                    Ok(OperandKind::Register(RegisterOperand {
                        class: RegisterClass::GprSp,
                        field,
                    }))
                }
                "amount" | "imm" | "pimm" | "simm" => {
                    Ok(OperandKind::Immediate(ImmediateOperand {
                        values: self.immediate_values(account, &field)?,
                        field,
                    }))
                }
                _ => unsupported!(Shape::UnknownOperand, "{}", account.prose.text()),
            },
        }
    }

    /// An enumerable operand from its value-table definition.
    fn enum_operand(&self, definition: &Definition, field: String) -> Result<OperandKind> {
        // Check the table is keyed on the operand's field.
        if definition.fields != [field.as_str()] {
            let keyed: Vec<String> = definition
                .fields
                .iter()
                .map(|name| format!("`{name}`"))
                .collect();
            fail!(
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
                unsupported!(Shape::ValueTable, "pattern `{pattern}`");
            }
            if pattern.bits.len() != width {
                fail!("pattern `{pattern}` is not the {width} bits of `{field}`");
            }
            if !values.insert(pattern.value()) {
                fail!("pattern `{pattern}` appears twice");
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
    fn logical_immediate(&self, encodedin: &EncodedIn) -> Result<OperandKind> {
        // Check the curated override is still needed.
        if encodedin.to_string() != "(imms :: immr)" {
            fail!("found `{encodedin}` where the curated override expects `(imms :: immr)`");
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
            self.free_field(field)?;
        }
        Ok(OperandKind::SplitImmediate(SplitImmediate {
            type_name: name.to_string(),
            fields: fields.iter().map(ToString::to_string).collect(),
        }))
    }

    /// The values the account states an immediate takes.
    ///
    /// Without a stated range, an immediate takes every value its field holds.
    fn immediate_values(&self, account: &Account, field: &str) -> Result<Primitive> {
        let width = u8::try_from(self.free_field(field)?.setting.width())
            .with_context(|| format!("width of field `{field}`"))?;

        // Read the range and multiple the account states.
        let text = account.prose.text();
        let Some(description) = prose::parse(&text)? else {
            unsupported!(Shape::Prose, "{text}");
        };
        let Some(range) = description.range() else {
            return Ok(Primitive::bits(width));
        };
        if range.min > 0 {
            unsupported!(Shape::PositiveMinimum, "range from {}", range.min);
        }

        // Build the values from the range.
        let multiple = description.multiple().unwrap_or(1);
        Ok(Primitive::from_range(
            range.min, range.max, multiple, width,
        )?)
    }
}

/// The segment named `field`.
pub(crate) fn segment<'a>(
    layout: &'a Encoding,
    field: &str,
) -> anyhow::Result<&'a isaspec::Segment> {
    layout
        .segment(field)
        .with_context(|| format!("no segment named `{field}`"))
}

/// The segment for one box of the register diagram.
///
/// A named box the encoding varies is a field. Any other box is fixed.
fn classify_segment(field_setting: &FieldSetting, operands: &[Operand]) -> anyhow::Result<Segment> {
    // Read the box's name, position and pattern.
    let name = field_setting.field.name.as_deref();
    let lsb = field_setting
        .field
        .shift()
        .context("field position")?
        .try_into()?;
    let value = setting_pattern(&field_setting.setting)
        .with_context(|| format!("field `{}`", name.unwrap_or("<unnamed>")))?;

    // Take a box whose bits are all pinned as fixed.
    if !value.is_variable() {
        return Ok(Segment::Fixed(isaspec::Segment {
            lsb,
            name: name.map(str::to_string),
            value,
            declared_ty: None,
        }));
    }

    // Require a name for a box the encoding varies.
    let Some(name) = name else {
        bail!("the unnamed field at bit {lsb} is `{value}`, which the encoding varies");
    };
    let source = field_source(name, &value, operands)?;
    Ok(Segment::Field(EncodingField {
        name: name.to_string(),
        lsb,
        value,
        source,
    }))
}

/// The source of a field the encoding varies.
///
/// A field is occupied by exactly one operand, except that a wholly
/// should-be field may be unoccupied.
fn field_source(field: &str, value: &BitPattern, operands: &[Operand]) -> anyhow::Result<Source> {
    let occupants: Vec<&Operand> = operands
        .iter()
        .filter(|operand| operand.occupies(field))
        .collect();
    match occupants.as_slice() {
        [operand] => Ok(operand_source(operand, field)),
        [] => unoccupied_source(field, value),
        _ => {
            let names: Vec<String> = occupants
                .iter()
                .map(|operand| format!("`{}`", operand.symbol))
                .collect();
            bail!("field `{field}` is occupied by {}", names.join(" and "));
        }
    }
}

/// The source of a field an operand occupies.
fn operand_source(operand: &Operand, field: &str) -> Source {
    let ir = operand.ir_name();
    match &operand.kind {
        OperandKind::Register(register) => Source::Mapped(Mapped {
            ir,
            callee: Callee::Type(register.class.type_name().to_string()),
        }),
        OperandKind::Enum(enumerable) => Source::Mapped(Mapped {
            ir,
            callee: Callee::Type(enumerable.type_name.clone()),
        }),
        OperandKind::Immediate(ImmediateOperand { values, .. }) => match values {
            Primitive::Bits(_) => Source::Direct(Direct { ir, bound: None }),
            // The field holds the value unchanged and shares its bound.
            Primitive::Bounded(bounded) => Source::Direct(Direct {
                ir,
                bound: Some(bounded.clone()),
            }),
            // The field holds the value's quotient by the stride, as two's
            // complement where the minimum is negative.
            Primitive::Progression(progression) => {
                let stride = progression.stride();
                let callee = if progression.min() < 0 {
                    Callee::Signed(stride)
                } else {
                    Callee::Scale(stride)
                };
                Source::Mapped(Mapped { ir, callee })
            }
        },
        OperandKind::SplitImmediate(_) => Source::Part(part_name(field)),
    }
}

/// The source of a field no operand occupies.
///
/// Only a wholly should-be field may go unoccupied.
fn unoccupied_source(field: &str, value: &BitPattern) -> anyhow::Result<Source> {
    if value.has_unconstrained_bit() {
        bail!("field `{field}` is free and no operand occupies it");
    }
    if value.recommended().is_none() {
        bail!(
            "field `{field}` is `{value}`, which no operand occupies and is not wholly should-be"
        );
    }
    Ok(Source::Recommended)
}

/// The identifier for a row's symbol.
///
/// A reserved row has none.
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
        unsupported!(Shape::ValueTable, "symbol `{symbol}`");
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
