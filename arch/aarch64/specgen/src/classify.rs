//! Classification of MRA encodings.
//!
//! The specification and its mappings are both built from a
//! classification.

use std::collections::HashSet;
use std::ops::Range;
use std::slice;

use anyhow::{Context, bail};
use heck::ToUpperCamelCase;
use isaspec::{
    Bit, BitPattern, Concat, Encoding, EncodingField, FileBit, FileChoice, FileRow, FileTable,
    FixedFile, FixedSlice, Optional, Primitive, RegisterSpelling, Segment, SegmentType, Slice,
    Spelling, SpellingRow, SpellingTable, Text,
};
use itertools::Itertools;
use mra::expr::{Call, Expr, Part, SliceBits};
use mra::spec::{
    Case, CaseSymbol, Definition, Explanation, ExplanationKind, FieldSetting, FieldSettings,
    InstFormSect, Notation, Placeholder, Symbol,
};

use crate::asmtemplate;
use crate::convert::{bit_pattern, setting_pattern, setting_type};
use crate::prose;
use crate::registers::{Arrangement, RegisterClass, RegisterFile};
use crate::support::{Error, Result, Shape, Unsupported, Within, fail, unsupported};

/// One operand of an encoding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Operand {
    /// The symbol naming the operand.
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
    pub field: String,
    pub form: RegisterForm,
}

impl RegisterOperand {
    /// The register's class.
    pub fn class(&self) -> RegisterClass {
        match &self.form {
            RegisterForm::Name(file) => file.class(),
            RegisterForm::Number(class) => *class,
            RegisterForm::Selected(selection) => selection.clear.class(),
        }
    }
}

/// The form a register operand's symbol takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterForm {
    /// Its name, such as `<Xn|SP>`.
    Name(RegisterFile),
    /// Its number, such as `<m>`.
    Number(RegisterClass),
    /// Its name, in the view one bit of another operand's field selects,
    /// such as `(<Wm>|<Xm>)`.
    Selected(WidthSelection),
}

/// A register's file, selected by one bit of another operand's field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidthSelection {
    /// The field holding the choice bit, such as `option`.
    pub field: String,
    /// The choice bit's position in the field.
    pub choice_bit: u8,
    /// The file when the bit is 0.
    pub clear: RegisterFile,
    /// The file when the bit is 1.
    pub set: RegisterFile,
}

impl WidthSelection {
    /// The file a value of the field selects.
    fn file(&self, value: u32) -> RegisterFile {
        if (value >> self.choice_bit) & 1 == 0 {
            self.clear
        } else {
            self.set
        }
    }
}

/// A value from a fixed variant list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumOperand {
    pub type_name: String,
    pub variants: Vec<EnumVariant>,
    /// The diagram fields its value table is keyed on.
    pub key: TableKey,
}

impl EnumOperand {
    /// Reports whether the operand occupies `field`: a diagram field its table
    /// is keyed on, or one of the encoding struct's fields it fills.
    fn occupies(&self, field: &str) -> bool {
        self.key.occupies(field)
    }

    /// Reports whether the operand has an `Absent` variant.
    fn has_absent(&self) -> bool {
        self.variants
            .iter()
            .any(|variant| variant.spelling == VariantSpelling::Absent)
    }

    /// The table spelling each variant by its text.
    ///
    /// Fails on an `Absent` variant, which has no text.
    fn table(&self) -> Result<SpellingTable> {
        let mut rows = Vec::new();
        for variant in &self.variants {
            let VariantSpelling::Text(written) = &variant.spelling else {
                fail!("variant `{}` has no text", variant.ident());
            };
            rows.push(SpellingRow {
                variant: written.ident.clone(),
                text: written.text.clone(),
            });
        }
        Ok(SpellingTable { rows })
    }
}

/// The diagram fields a value table is keyed on, most significant first.
///
/// This may arise when a table in the MRA is explicitly keyed on multiple
/// diagram fields, such as the vector register arrangement in `CNT_asimdmisc_R`
/// keyed on `size` and `Q`. Alternatively, it can also happen when a single
/// diagram field is partly fixed by the encoding, such as the `option` field in
/// `PRFM_P_ldst_regoff` having pattern `x1x`. In this case we represent it in
/// the encoding as two fields `option_2` and `option_0`, and the table key on
/// `option` becomes a key on two encoding fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableKey {
    /// The diagram fields, most significant first.
    columns: Vec<Segment>,
}

impl TableKey {
    /// The key of a value table keyed on the diagram fields `names`.
    fn new(layout: &Encoding, names: &[&str]) -> Result<Self> {
        let mut columns = Vec::new();
        for name in names {
            columns.push(table_segment(layout, name)?.clone());
        }
        Ok(Self { columns })
    }

    /// The diagram fields it is keyed on.
    pub fn columns(&self) -> &[Segment] {
        &self.columns
    }

    /// The names of the diagram fields, as the value table calls them.
    pub fn column_names(&self) -> anyhow::Result<Vec<&str>> {
        let mut names = Vec::new();
        for column in &self.columns {
            let Some(name) = column.name() else {
                bail!("a diagram field a value table is keyed on has no name");
            };
            names.push(name);
        }
        Ok(names)
    }

    /// Reports whether the key holds `field`: a diagram field it is keyed on,
    /// or a field of the encoding struct one of them holds.
    fn occupies(&self, field: &str) -> bool {
        self.columns.iter().any(|column| column.holds(field))
    }

    /// The fields of the encoding struct it fills, most significant first.
    pub fn fields(&self) -> Vec<&EncodingField> {
        self.columns.iter().flat_map(Segment::fields).collect()
    }

    /// The key's bit pattern, its diagram fields' patterns concatenated.
    ///
    /// For example, `xxx` for `CNT_asimdmisc_R`'s key on `size` and `Q`, and
    /// `x1x` for `PRFM_P_ldst_regoff`'s key on `option`.
    pub fn pattern(&self) -> anyhow::Result<BitPattern> {
        let mut bits = Vec::new();
        for column in &self.columns {
            bits.extend_from_slice(column.pattern()?.bits());
        }
        BitPattern::from_bits(bits)
    }

    /// The value each field of the encoding struct holds where the key holds
    /// `value`, most significant first.
    ///
    /// For example, `CNT_asimdmisc_R`'s `16B` is `0b001` over `size` and `Q`,
    /// which is `0b00` in `size` and `0b1` in `Q`.
    pub fn field_values(&self, value: u64) -> anyhow::Result<Vec<u64>> {
        // Split the value by column, then each column by its fields.
        let mut values = Vec::new();
        for (column, bits) in self.column_values(value)? {
            values.extend(column.field_values(bits)?);
        }
        Ok(values)
    }

    /// Each diagram field with the value it holds where the key holds `value`.
    fn column_values(&self, value: u64) -> anyhow::Result<Vec<(&Segment, u64)>> {
        let mut values = Vec::new();
        let mut low = self.pattern()?.width();
        for column in &self.columns {
            let width = column.pattern()?.width();
            low -= width;
            values.push((column, (value >> low) & ((1 << width) - 1)));
        }
        Ok(values)
    }

    /// The value the diagram field `name` holds where the key holds `value`.
    ///
    /// For example, `ADDV_asimdall_only`'s `8H` is `0b011` over `size` and `Q`,
    /// which is `0b01` in `size`.
    fn column_value(&self, name: &str, value: u32) -> anyhow::Result<u32> {
        for (column, bits) in self.column_values(value.into())? {
            if column.name() == Some(name) {
                return Ok(bits.try_into()?);
            }
        }
        bail!("a value table key has no diagram field `{name}`");
    }

    /// A row's patterns as one over the key.
    ///
    /// For example, `CNT_asimdmisc_R`'s row of `00` under `size` and `1` under
    /// `Q` is `001`.
    fn row_pattern(&self, case: &Case) -> Result<BitPattern> {
        if case.patterns.len() != self.columns.len() {
            fail!(
                "a row has {} patterns for a key of {} fields",
                case.patterns.len(),
                self.columns.len()
            );
        }
        let mut bits = Vec::new();
        for (mask, column) in case.patterns.iter().zip(&self.columns) {
            let width = column.pattern()?.width();
            let pattern = bit_pattern(mask)?;
            if pattern.width() != width {
                fail!("pattern `{mask}` is not the {width} bits of its field");
            }
            bits.extend_from_slice(pattern.bits());
        }
        Ok(BitPattern::from_bits(bits)?)
    }
}

/// One variant of an enum operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    /// The value of its table's key that encodes it.
    ///
    /// For example, `CNT_asimdmisc_R`'s `16B` is `0b001` over `size` and `Q`.
    pub value: u32,
    pub spelling: VariantSpelling,
}

/// How a variant is written in assembly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariantSpelling {
    /// As text, such as `#0`.
    Text(VariantText),
    /// By omitting the operand's optional group.
    Absent,
}

/// The text a variant is written as, and the name made from it: `#0` and
/// `Amount0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VariantText {
    pub ident: String,
    pub text: String,
}

impl EnumVariant {
    /// A variant of the operand `symbol` written as `spelling`, with a name
    /// made from it: `#0` under `<amount>` is `Amount0`.
    fn new(symbol: &str, value: u32, spelling: &str) -> Result<Self> {
        Ok(Self {
            value,
            spelling: VariantSpelling::Text(VariantText {
                ident: variant_ident(symbol, spelling)?,
                text: normalize_text(spelling),
            }),
        })
    }

    /// A variant whose assembly omits the operand's optional group.
    fn absent(value: u32) -> Self {
        Self {
            value,
            spelling: VariantSpelling::Absent,
        }
    }

    /// The variant's name in the IR's enum: the one made from its text, or
    /// `Absent`.
    pub fn ident(&self) -> &str {
        match &self.spelling {
            VariantSpelling::Text(written) => &written.ident,
            VariantSpelling::Absent => "Absent",
        }
    }
}

/// An immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateOperand {
    /// The fields holding the value, most significant first: `imm12`, `hw_0`
    /// for `hw` at `0x`, or `immhi` and `immlo`.
    pub fields: Vec<ImmediateField>,
    /// The values the assembly programmer may write.
    pub values: Primitive,
}

/// A field of the encoding struct holding part of an immediate's value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateField {
    pub name: String,
    pub width: u8,
}

impl From<&EncodingField> for ImmediateField {
    fn from(field: &EncodingField) -> ImmediateField {
        ImmediateField {
            name: field.name.clone(),
            width: field.value.width(),
        }
    }
}

impl ImmediateOperand {
    /// The field holding the value, if it is held in just one.
    pub fn field(&self) -> Option<&str> {
        if let [field] = self.fields.as_slice() {
            return Some(&field.name);
        }
        None
    }

    /// The bits of the value the field `name` holds: `TBZ_only_testbranch`'s
    /// `b5` holds bit 5 of `b5:b40`.
    pub fn bits(&self, name: &str) -> Option<Range<u8>> {
        let mut lsb = 0;
        for field in self.fields.iter().rev() {
            let end = lsb + field.width;
            if field.name == name {
                return Some(lsb..end);
            }
            lsb = end;
        }
        None
    }
}

/// An immediate split across fields whose type is defined outside the
/// specification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitImmediate {
    /// The name of the custom type.
    pub type_name: String,
    pub fields: Vec<String>,
}

impl Operand {
    /// Reports whether the operand occupies the named field.
    pub fn occupies(&self, field: &str) -> bool {
        match &self.kind {
            OperandKind::Register(RegisterOperand {
                field: occupied, ..
            }) => occupied == field,
            OperandKind::Enum(enumerable) => enumerable.occupies(field),
            OperandKind::Immediate(ImmediateOperand { fields, .. }) => {
                fields.iter().any(|occupied| occupied.name == field)
            }
            OperandKind::SplitImmediate(SplitImmediate { fields, .. }) => {
                fields.iter().any(|occupied| occupied == field)
            }
        }
    }

    /// The name of the operand's IR field.
    pub fn ir_name(&self) -> String {
        // Heuristic: the first spelling, lowercased.
        self.symbol.first_alternative().to_ascii_lowercase()
    }

    /// How the instruction word represents the operand's value.
    pub fn representation(&self) -> Representation<'_> {
        match &self.kind {
            OperandKind::Register(register) => Representation::Typed {
                type_name: register.class().type_name(),
                field: &register.field,
            },
            OperandKind::Enum(EnumOperand {
                type_name,
                variants: _,
                key,
            }) => match key.fields()[..] {
                [field] => Representation::Typed {
                    type_name,
                    field: &field.name,
                },
                _ => Representation::Tuple { type_name, key },
            },
            OperandKind::Immediate(ImmediateOperand { fields, values }) => match values {
                Primitive::Bits(_) | Primitive::Bounded(_) => Representation::Direct { fields },
                Primitive::Progression(progression) => {
                    let stride = progression.stride();
                    if progression.min() < 0 {
                        Representation::Signed { stride, fields }
                    } else {
                        Representation::Scaled { stride, fields }
                    }
                }
            },
            OperandKind::SplitImmediate(SplitImmediate { type_name, fields }) => {
                Representation::Custom { type_name, fields }
            }
        }
    }
}

/// How the instruction word represents an operand's value.
#[derive(Debug)]
pub enum Representation<'a> {
    /// The fields hold the value: `MOVZ_64_movewide`'s `<imm>` in `imm16`.
    Direct { fields: &'a [ImmediateField] },
    /// The fields hold the value divided by the stride: `LDR_64_ldst_pos`'s
    /// `<pimm>`, a multiple of 8, in `imm12`.
    Scaled {
        stride: u32,
        fields: &'a [ImmediateField],
    },
    /// The fields hold the value divided by the stride, as two's complement:
    /// `B_only_branch_imm`'s `<label>`, a multiple of 4, in `imm26`, and
    /// `ADRP_only_pcreladdr`'s, a multiple of 4096, in `immhi` and `immlo`.
    Signed {
        stride: u32,
        fields: &'a [ImmediateField],
    },
    /// The field holds the value as its type represents it: a register's
    /// number, as `<Xd>` in `Rd`, or an enum's code, as
    /// `ADD_64_addsub_shift`'s `<shift>` in `shift`.
    Typed { type_name: &'a str, field: &'a str },
    /// The fields hold the value as its type represents it, as a tuple:
    /// `PRFM_P_ldst_regoff`'s `<extend>` in `option_2` and `option_0`, the
    /// bits of `option` at `x1x` the encoding leaves free, or
    /// `CNT_asimdmisc_R`'s `<T>` in `size` and `Q`.
    Tuple {
        type_name: &'a str,
        key: &'a TableKey,
    },
    /// The fields hold the value as its custom type represents it, as a
    /// tuple: the logical immediate's `N`, `immr` and `imms`.
    Custom {
        type_name: &'a str,
        fields: &'a [String],
    },
}

/// An encoding's operands in assembly-template order.
#[derive(Debug)]
pub struct Operands(Vec<Operand>);

impl Operands {
    /// One operand for each symbol of a template.
    ///
    /// A placeholder may occur more than once, as `CNT_asimdmisc_R`'s `<T>`
    /// after both registers. Every occurrence must classify to the same operand.
    fn new(operands: Vec<Operand>) -> Result<Self> {
        let mut unique: Vec<Operand> = Vec::new();
        for operand in operands {
            match unique.iter().find(|first| first.symbol == operand.symbol) {
                Some(first) if *first == operand => {}
                Some(_) => fail!("`{}` occurs twice as different operands", operand.symbol),
                None => unique.push(operand),
            }
        }
        Ok(Self(unique))
    }

    pub fn iter(&self) -> slice::Iter<'_, Operand> {
        self.0.iter()
    }

    /// The single operand a placeholder corresponds to.
    fn named_by(&self, placeholder: &Placeholder) -> Result<&Operand> {
        let Notation::Symbol(symbol) = &placeholder.notation else {
            fail!("literal placeholder");
        };
        self.named(symbol)
    }

    /// The single operand with the symbol `symbol`.
    fn named(&self, symbol: &Symbol) -> Result<&Operand> {
        let matching: Vec<&Operand> = self
            .iter()
            .filter(|operand| operand.symbol == *symbol)
            .collect();
        let [operand] = matching.as_slice() else {
            fail!("{} operands have the symbol `{symbol}`", matching.len());
        };
        Ok(operand)
    }

    fn occupying<'a>(&'a self, field: &str) -> impl Iterator<Item = &'a Operand> {
        self.iter().filter(move |operand| operand.occupies(field))
    }

    /// The one operand occupying `field`.
    ///
    /// Errors if several do.
    fn occupant(&self, field: &str) -> anyhow::Result<Option<&Operand>> {
        match self.occupying(field).at_most_one() {
            Ok(occupant) => Ok(occupant),
            Err(occupants) => {
                let names = occupants
                    .map(|operand| format!("`{}`", operand.symbol))
                    .join(" and ");
                bail!("field `{field}` is occupied by {names}");
            }
        }
    }
}

impl<'a> IntoIterator for &'a Operands {
    type Item = &'a Operand;
    type IntoIter = slice::Iter<'a, Operand>;

    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// A classified encoding.
#[derive(Debug)]
pub struct Classification {
    /// The encoding's name, such as `ADD_64_addsub_shift`.
    pub name: String,
    pub operands: Operands,
    /// The instruction word's layout.
    ///
    /// The specification records it as the entry's encoding.
    pub layout: Encoding,
    /// The assembly template's syntax terms.
    pub terms: Vec<isaspec::Term>,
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

/// Classify `encoding`.
///
/// An encoding in a shape classification does not support is an outcome.
/// An error is a defensive check the MRA fails.
pub fn classify_encoding(
    inst_form_sect: &InstFormSect,
    encoding: &mra::spec::Encoding,
    field_settings: &FieldSettings,
) -> anyhow::Result<Outcome> {
    match Classifier::new(inst_form_sect, encoding, field_settings).classify() {
        Ok(classification) => Ok(Outcome::Classified(classification)),
        Err(Error::Unsupported(unsupported)) => Ok(Outcome::Unsupported(unsupported)),
        Err(Error::Failed(error)) => Err(error),
    }
}

/// One choice of a register's width in an alternation.
struct WidthChoice {
    /// The register's symbol, less its width letter.
    symbol: Symbol,
    /// The field the register is encoded in.
    field: String,
    choice: prose::RegisterChoice,
}

/// An alternation, by the shapes classification supports.
enum Alternation<'t> {
    /// A number written by name where a table gives one, `(<prfop>|#<imm5>)`.
    NamedNumber(NumberChoices<'t>),
    /// A register written in either of its widths, `(<Wm>|<Xm>)`.
    SelectedRegister([&'t Placeholder; 2]),
}

impl<'t> Alternation<'t> {
    /// The alternation's shape, or `None` for one classification does not
    /// support.
    fn from_choices(choices: &[asmtemplate::Template<'t>]) -> Option<Self> {
        // Split the two choices: `<prfop>` and `#<imm5>`, or `<Wm>` and `<Xm>`.
        let [first, second] = choices else {
            return None;
        };

        // Tell the shapes apart by their terms.
        match (first.terms.as_slice(), second.terms.as_slice()) {
            // A placeholder, then a prefix and a placeholder: `<prfop>` and
            // `#<imm5>`.
            (
                [asmtemplate::Term::Placeholder(named)],
                [
                    asmtemplate::Term::Text(prefix),
                    asmtemplate::Term::Placeholder(number),
                ],
            ) => Some(Self::NamedNumber(NumberChoices {
                named,
                prefix,
                number,
            })),
            // Two placeholders: `<Wm>` and `<Xm>`.
            ([asmtemplate::Term::Placeholder(first)], [asmtemplate::Term::Placeholder(second)]) => {
                Some(Self::SelectedRegister([first, second]))
            }
            _ => None,
        }
    }
}

/// The two choices of a number written by name where a table gives one:
/// `<prfop>` and `#<imm5>`.
struct NumberChoices<'t> {
    /// The placeholder whose table names numbers, `<prfop>`.
    named: &'t Placeholder,
    /// The text written before the number, `#`.
    prefix: &'t str,
    /// The placeholder for the number, `<imm5>`.
    number: &'t Placeholder,
}

/// A classifier for determining an encoding's operands and their correspondence
/// to the IR.
struct Classifier<'a> {
    encoding: &'a mra::spec::Encoding,
    field_settings: &'a FieldSettings,
    explanations: Vec<&'a Explanation>,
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
        }
    }

    /// The encoding's classification, or why it does not classify.
    fn classify(&self) -> Result<Classification> {
        // Lay out the word from the register diagram.
        let mut layout = self.layout()?;

        // Parse the assembly template.
        let template = &self.encoding.asmtemplate;
        let parsed = asmtemplate::parse(template)
            .within(template)?
            .with_spaces_in_groups();

        // Classify the operands in the order the template names them.
        let operands = Operands::new(self.operands(&parsed.terms, &layout)?)?;

        // Classify the template's terms.
        let terms = self
            .syntax_terms(&parsed.terms, &operands)
            .within(template)?;

        // Give each field the type the operand occupying it declares.
        //
        // A field is occupied by one operand, or by none where its bits are
        // all should-be.
        let mut names = HashSet::new();
        for field in layout.fields_mut() {
            if !names.insert(field.name.clone()) {
                fail!("field `{}` appears twice", field.name);
            }
            match operands.occupant(&field.name)? {
                Some(operand) => match (&field.declared_ty, declared_type(operand)) {
                    (_, None) => {}
                    (None, operand_ty) => field.declared_ty = operand_ty,
                    (Some(_), Some(_)) => fail!(
                        "field `{}` is typed by both its diagram and its operand",
                        field.name
                    ),
                },
                None => check_unoccupied(&field.name, field.value.as_pattern())?,
            }
        }
        Ok(Classification {
            name: self.encoding.name.clone(),
            operands,
            layout,
            terms,
        })
    }

    /// The instruction word's layout from the register diagram.
    ///
    /// No field has a declared type, which comes from the operand occupying
    /// it.
    fn layout(&self) -> Result<Encoding> {
        let mut segments = Vec::new();
        for field_setting in &self.field_settings.fields {
            segments.push(box_segment(field_setting)?);
        }
        Ok(Encoding { segments })
    }

    /// The operands a template's terms stand for, in the order they name them.
    fn operands(&self, terms: &[asmtemplate::Term], layout: &Encoding) -> Result<Vec<Operand>> {
        let mut operands = Vec::new();
        for term in terms {
            match term {
                asmtemplate::Term::Text(_) => {}
                asmtemplate::Term::Placeholder(placeholder) => {
                    operands.extend(self.operand(placeholder, layout).within(*placeholder)?);
                }
                asmtemplate::Term::Optional(template) => {
                    operands.extend(self.operands(&template.terms, layout)?);
                }
                asmtemplate::Term::Alternation(choices) => {
                    operands.push(match Alternation::from_choices(choices) {
                        Some(Alternation::NamedNumber(number)) => {
                            self.named_number(&number, layout)?
                        }
                        Some(Alternation::SelectedRegister(registers)) => {
                            self.selected_register(registers, layout)?
                        }
                        None => unsupported!(Shape::Alternation, "`{term}`"),
                    });
                }
            }
        }
        Ok(operands)
    }

    /// A register written in either of its widths, as `(<Wm>|<Xm>)`.
    fn selected_register(
        &self,
        [first, second]: [&Placeholder; 2],
        layout: &Encoding,
    ) -> Result<Operand> {
        // Read the register and condition each choice names: `<Wm>` when
        // `option<0>` is 0, and `<Xm>` when it is 1.
        let first = self.width_choice(first, layout)?;
        let second = self.width_choice(second, layout)?;

        // Check both name one register, `m` in `Rm`.
        let (a, b) = (&first.choice, &second.choice);
        if (&first.symbol, a.register.class(), &first.field)
            != (&second.symbol, b.register.class(), &second.field)
        {
            unsupported!(Shape::Alternation, "choices name different registers");
        }

        // Check one bit selects between them, `option<0>`.
        if (&a.field, a.choice_bit) != (&b.field, b.choice_bit) || a.value == b.value {
            fail!("choices are not selected by the two values of one bit");
        }
        let (clear, set) = if a.value == 0 {
            (a.register, b.register)
        } else {
            (b.register, a.register)
        };

        Ok(Operand {
            symbol: first.symbol,
            kind: OperandKind::Register(RegisterOperand {
                field: first.field,
                form: RegisterForm::Selected(WidthSelection {
                    field: a.field.clone(),
                    choice_bit: a.choice_bit,
                    clear,
                    set,
                }),
            }),
        })
    }

    /// The register one choice of an alternation names, and the condition its
    /// prose states for selecting it.
    fn width_choice(&self, placeholder: &Placeholder, layout: &Encoding) -> Result<WidthChoice> {
        // Read the choice's account: `<Wm>`'s is "When option<0> is set to 0,
        // is the 32-bit name of the general-purpose index register".
        let explanation = self.explanation(placeholder)?;
        let (Notation::Symbol(symbol), ExplanationKind::Account(account), Some(encodedin)) = (
            &placeholder.notation,
            &explanation.kind,
            &explanation.encodedin,
        ) else {
            unsupported!(
                Shape::Alternation,
                "choice `{}` is not a register",
                placeholder.notation
            );
        };
        let text = account.prose.text();
        let Some(prose::Description::RegisterChoice(choice)) = prose::parse(&text)? else {
            unsupported!(Shape::Prose, "{text}");
        };

        // Find the field holding the register's number.
        let field = filled_field(layout, one_field(encodedin)?)?;
        Ok(WidthChoice {
            symbol: choice_symbol(symbol)?,
            field: field.name.clone(),
            choice,
        })
    }

    /// A number written by name where a table gives one, as
    /// `(<prfop>|#<imm5>)`.
    ///
    /// It is an enum: a variant for each row of the table, and one written as
    /// the number for each value the rows do not name, such as `Prfop24` for
    /// `#24`.
    fn named_number(&self, choices: &NumberChoices, layout: &Encoding) -> Result<Operand> {
        // Take the named choice's symbol, `<prfop>`.
        let Notation::Symbol(symbol) = &choices.named.notation else {
            fail!("literal placeholder in a choice");
        };

        // Classify the number, `<imm5>` in `Rt`.
        let Some(Operand {
            symbol: number_symbol,
            kind: OperandKind::Immediate(immediate),
        }) = self
            .operand(choices.number, layout)
            .within(choices.number)?
        else {
            unsupported!(
                Shape::Alternation,
                "`{}` is not an immediate",
                choices.number.notation
            );
        };

        // Check `<imm5>` is one field and takes every value of it, so each is a
        // variant.
        let Some(field) = immediate.field() else {
            unsupported!(
                Shape::Alternation,
                "`{number_symbol}` is encoded in several fields"
            );
        };
        let Primitive::Bits(bits) = &immediate.values else {
            unsupported!(
                Shape::Alternation,
                "`{number_symbol}` takes only some values of `{field}`"
            );
        };
        let Some(count) = 1u32.checked_shl(u32::from(bits.width)) else {
            fail!("`{field}` is too wide to enumerate");
        };

        // Check the table's closing statement says to write the numbers its
        // rows do not name as `<imm5>`.
        let table = self.value_table(choices.named)?;
        let Some(prose::ClosingStatement::OtherEncodings(other)) = closing_statement(table)? else {
            unsupported!(
                Shape::Alternation,
                "`{}` names every value",
                choices.named.notation
            );
        };
        if other.field != field || other.symbol != number_symbol {
            fail!(
                "the table says to write other values of `{}` as `{}`, not `{field}` as `{number_symbol}`",
                other.field,
                other.symbol
            );
        }

        // Find the field, whose type may exclude values: `Rt != 11xxx`, the
        // values `RPRFM` owns.
        let encoded = encoding_field(layout, field)?;

        // Check no row is reserved, since the values the rows leave are written
        // as the number.
        if table
            .cases
            .iter()
            .any(|case| case.symbol == CaseSymbol::Reserved)
        {
            unsupported!(Shape::ValueTable, "a reserved row");
        }

        // Make each row a variant with its value and its text.
        let key = TableKey::new(layout, &[field])?;
        let rows = row_values(table, &key)?;
        let mut variants = Vec::new();
        for row in &rows {
            let CaseSymbol::Symbol(name) = &row.case.symbol else {
                unsupported!(
                    Shape::ValueTable,
                    "row `{}`",
                    row.case.patterns.iter().join(" ")
                );
            };
            if !encoded.admits(row.value.into()) {
                fail!(
                    "row `{name}` writes {}, which the type of `{field}` excludes",
                    row.value
                );
            }
            variants.push(EnumVariant::new(symbol.name(), row.value, name)?);
        }

        // Make each value the rows do not name, and the field's type admits, a
        // variant written as the number: `Prfop24` as `#24`.
        let named: Vec<u32> = rows.iter().map(|row| row.value).collect();
        let unnamed: Vec<u32> = (0..count).filter(|value| !named.contains(value)).collect();
        let mut numbered = 0;
        for &value in &unnamed {
            if !encoded.admits(value.into()) {
                continue;
            }
            let text = format!("{}{value}", normalize_text(choices.prefix));
            variants.push(EnumVariant::new(symbol.name(), value, &text)?);
            numbered += 1;
        }

        // Name the type for the table's link, or for its named rows alone where
        // the field's type excludes every value they leave to a number:
        // `PrefetchOpNamed`.
        let link = &choices.named.link;
        let Some(name) = enum_type_name(link) else {
            unsupported!(Shape::UnnamedValueTable, "`{link}`");
        };
        let type_name = if numbered == unnamed.len() {
            name.to_string()
        } else if numbered == 0 {
            format!("{name}Named")
        } else {
            unsupported!(
                Shape::Alternation,
                "the type of `{field}` excludes some of the values `{link}` leaves to a number"
            );
        };
        Ok(Operand {
            symbol: symbol.clone(),
            kind: OperandKind::Enum(EnumOperand {
                type_name,
                variants,
                key,
            }),
        })
    }

    /// The operand a placeholder stands for.
    fn operand(&self, placeholder: &Placeholder, layout: &Encoding) -> Result<Option<Operand>> {
        // Find the placeholder's explanation and its symbol.
        let explanation = self.explanation(placeholder)?;
        let Notation::Symbol(symbol) = &placeholder.notation else {
            unsupported!(Shape::Placeholder, "literal text");
        };

        // Skip a width specifier.
        if self.is_width_specifier(placeholder)? {
            return Ok(None);
        }

        // Skip an element's index. The element's placeholder spells it.
        if self.is_element_index(placeholder)? {
            return Ok(None);
        }

        // Classify from the curated link or the encoding expression.
        let Some(encodedin) = explanation.encodedin.as_ref() else {
            unsupported!(Shape::Unencoded, "not encoded in the word");
        };
        let kind = if placeholder.link == "imm__bitmask" {
            self.logical_immediate(encodedin, layout)?
        } else {
            self.kind(symbol.name(), explanation, encodedin, layout)?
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

    fn kind(
        &self,
        symbol: &str,
        explanation: &Explanation,
        encodedin: &Expr,
        layout: &Encoding,
    ) -> Result<OperandKind> {
        match &explanation.kind {
            ExplanationKind::Definition(definition) => self.enum_operand(
                symbol,
                &explanation.link,
                definition,
                &encoded_fields(encodedin)?,
                layout,
            ),
            ExplanationKind::Account(account) => match prose::parse(&account.prose.text())? {
                // A register written by its name.
                Some(prose::Description::RegisterName(file)) => {
                    self.register_operand(RegisterForm::Name(file), encodedin, layout)
                }
                // A register written by its number.
                Some(prose::Description::RegisterNumber(class)) => {
                    self.register_operand(RegisterForm::Number(class), encodedin, layout)
                }
                // A register a choice selects, where the encoding fixes the
                // choice: the shifted-register byte forms' `<Xm>`, with
                // `option` fixed at `011`.
                Some(prose::Description::RegisterChoice(choice)) => {
                    check_fixed_choice(&choice, layout)?;
                    self.register_operand(RegisterForm::Name(choice.register), encodedin, layout)
                }
                // An amount whose presence the encoding records is an enum.
                Some(prose::Description::AmountPresence(presence)) => {
                    self.presence_operand(symbol, &explanation.link, &presence, encodedin, layout)
                }
                // An immediate takes the values its sentence states.
                Some(prose::Description::Immediate(immediate)) => {
                    self.immediate_operand(&immediate, encodedin, layout)
                }
                None => unsupported!(Shape::Prose, "{}", account.prose.text()),
            },
        }
    }

    /// A register encoded in one field.
    fn register_operand(
        &self,
        form: RegisterForm,
        encodedin: &Expr,
        layout: &Encoding,
    ) -> Result<OperandKind> {
        // Find the field holding the register's number.
        let field = filled_field(layout, one_field(encodedin)?)?;
        Ok(OperandKind::Register(RegisterOperand {
            field: field.name.clone(),
            form,
        }))
    }

    /// An immediate held in one field, or in several whole fields
    /// concatenated.
    fn immediate_operand(
        &self,
        immediate: &prose::Immediate,
        encodedin: &Expr,
        layout: &Encoding,
    ) -> Result<OperandKind> {
        // Find the field or fields holding the value: `imm12`, `hw_0` for
        // `hw` at `0x`, or `immhi` and `immlo`.
        let names = encoded_fields(encodedin)?;
        let mut fields = Vec::new();
        if let [name] = names.as_slice() {
            fields.push(filled_field(layout, name)?);
        } else {
            for name in names {
                fields.push(free_field(layout, name)?);
            }
        }

        // Read the values the account states over the fields' width.
        let width = fields.iter().map(|field| field.value.width()).sum();
        let values = self.immediate_values(immediate, width)?;

        // Check a value over several fields is whole or signed.
        if fields.len() > 1 {
            match &values {
                Primitive::Bits(_) => {}
                Primitive::Progression(progression) if progression.min() < 0 => {}
                Primitive::Bounded(_) | Primitive::Progression(_) => unsupported!(
                    Shape::FieldExpression,
                    "`{encodedin}` holds a bounded or unsigned scaled value"
                ),
            }
        }
        Ok(OperandKind::Immediate(ImmediateOperand {
            fields: fields.into_iter().map(ImmediateField::from).collect(),
            values,
        }))
    }

    /// An enumerable operand from its value-table definition, keyed on the
    /// diagram fields `columns`.
    ///
    /// A vector element's size table is read together with its index table.
    /// Each size and index is one variant.
    fn enum_operand(
        &self,
        symbol: &str,
        link: &str,
        definition: &Definition,
        columns: &[&str],
        layout: &Encoding,
    ) -> Result<OperandKind> {
        // Make a variant for each value the rows give.
        let key = TableKey::new(layout, columns)?;
        let variants = match self.element_indexes(definition, columns)? {
            Some(indexes) => element_variants(symbol, definition, indexes, &key)?,
            None => row_variants(symbol, definition, &key)?,
        };

        // Name the type for the table's link.
        let Some(type_name) = enum_type_name(link) else {
            unsupported!(Shape::UnnamedValueTable, "`{link}`");
        };
        Ok(OperandKind::Enum(EnumOperand {
            type_name: type_name.to_string(),
            variants,
            key,
        }))
    }

    /// The index table paired with an element size table.
    ///
    /// Both are encoded in `columns`. `None` when the table does not give an
    /// element's size, or when no index table is encoded in the same fields.
    ///
    /// `UMOV_asimdins_W_w`'s `<Ts>` and `<index>` are both encoded in `imm5`.
    /// `MUL_asimdelem_R`'s `<Ts>` is an element size too, but its index is
    /// encoded in other fields.
    fn element_indexes(
        &self,
        sizes: &Definition,
        columns: &[&str],
    ) -> Result<Option<&'a Definition>> {
        // Check the table gives an element's size.
        if table_intro(sizes) != Some(prose::TableIntro::ElementSize) {
            return Ok(None);
        }

        // Find the element index tables encoded in the same fields.
        let mut found = Vec::new();
        for &explanation in &self.explanations {
            let (ExplanationKind::Definition(table), Some(encodedin)) =
                (&explanation.kind, &explanation.encodedin)
            else {
                continue;
            };
            if table_intro(table) == Some(prose::TableIntro::ElementIndex)
                && encodedin.fields().as_deref() == Some(columns)
            {
                found.push(table);
            }
        }
        match found.as_slice() {
            [] => Ok(None),
            [indexes] => Ok(Some(*indexes)),
            _ => unsupported!(
                Shape::ValueTable,
                "{} element index tables encoded in {columns:?}",
                found.len()
            ),
        }
    }

    /// An amount whose presence the encoding records, as an enum.
    ///
    /// Its assembly omits the group for `Absent` and is `#0` for `Amount0`:
    /// `LDRB_32BL_ldst_regoff`'s `<amount>` is `Absent` where `S` is clear.
    fn presence_operand(
        &self,
        symbol: &str,
        link: &str,
        presence: &prose::AmountPresence,
        encodedin: &Expr,
        layout: &Encoding,
    ) -> Result<OperandKind> {
        // Check the sentence names the one-bit field the account is encoded in.
        let field = free_field(layout, one_field(encodedin)?)?;
        if presence.field != field.name || field.value.width() != 1 {
            fail!(
                "the amount is encoded in `{}`, not one-bit `{}`",
                presence.field,
                field.name
            );
        }

        // Make a variant for each spelling, and name the type for the link.
        let variants = vec![
            EnumVariant::absent(presence.absent.into()),
            EnumVariant::new(symbol, presence.present.into(), "#0")?,
        ];
        let Some(type_name) = enum_type_name(link) else {
            unsupported!(Shape::UnnamedValueTable, "`{link}`");
        };
        Ok(OperandKind::Enum(EnumOperand {
            type_name: type_name.to_string(),
            variants,
            key: TableKey::new(layout, &[&field.name])?,
        }))
    }

    /// The logical (bitmask) immediate.
    ///
    /// Its encoding expression omits `N`. A variable `N` in the register
    /// diagram selects the 64-bit form.
    fn logical_immediate(&self, encodedin: &Expr, layout: &Encoding) -> Result<OperandKind> {
        // Check the curated override is still needed.
        if encodedin.to_string() != "(imms :: immr)" {
            fail!("found `{encodedin}` where the curated override expects `(imms :: immr)`");
        }

        // Select the form by `N`.
        let n_variable = layout.segment("N").and_then(Segment::as_field).is_some();
        let (name, fields): (&str, &[&str]) = if n_variable {
            ("LogicalImmediate64", &["N", "immr", "imms"])
        } else {
            ("LogicalImmediate32", &["immr", "imms"])
        };

        // Check the fields are free.
        for field in fields {
            free_field(layout, field)?;
        }
        Ok(OperandKind::SplitImmediate(SplitImmediate {
            type_name: name.to_string(),
            fields: fields.iter().map(ToString::to_string).collect(),
        }))
    }

    /// The values the account states an immediate takes.
    fn immediate_values(&self, immediate: &prose::Immediate, width: u8) -> Result<Primitive> {
        // Check the range starts at or below zero.
        let range = immediate.range();
        if range.min > 0 {
            unsupported!(Shape::PositiveMinimum, "range from {}", range.min);
        }

        // Build the values from the range.
        let multiple = immediate.multiple().unwrap_or(1);
        Ok(Primitive::from_range(
            range.min, range.max, multiple, width,
        )?)
    }

    /// The syntax of a template's terms.
    fn syntax_terms(
        &self,
        terms: &[asmtemplate::Term],
        operands: &Operands,
    ) -> Result<Vec<isaspec::Term>> {
        let mut syntax = Vec::new();
        let mut rest = terms.iter();
        while let Some(term) = rest.next() {
            syntax.push(match term {
                asmtemplate::Term::Text(text) => isaspec::Term::Text(Text {
                    text: normalize_text(text),
                }),
                asmtemplate::Term::Placeholder(specifier)
                    if self.is_width_specifier(specifier)? =>
                {
                    let Some(asmtemplate::Term::Placeholder(number)) = rest.next() else {
                        fail!(
                            "no register number follows the width specifier `{}`",
                            specifier.notation
                        );
                    };
                    isaspec::Term::Placeholder(
                        self.syntax_register_number(specifier, number, operands)
                            .within(*specifier)?,
                    )
                }
                asmtemplate::Term::Placeholder(size) if self.is_element(size)? => {
                    // Consume the `[<index>]` after an element's size. The
                    // size's placeholder spells the whole element:
                    // `<Ts>[<index>]` is the field `ts`, written `b[3]`.
                    let (
                        Some(asmtemplate::Term::Text("[")),
                        Some(asmtemplate::Term::Placeholder(index)),
                        Some(asmtemplate::Term::Text("]")),
                    ) = (rest.next(), rest.next(), rest.next())
                    else {
                        fail!("no `[<index>]` follows the element `{}`", size.notation);
                    };
                    if !self.is_element_index(index)? {
                        fail!(
                            "`{}` after the element `{}` is not its index",
                            index.notation,
                            size.notation
                        );
                    }
                    isaspec::Term::Placeholder(
                        self.syntax_placeholder(size, operands).within(*size)?,
                    )
                }
                asmtemplate::Term::Placeholder(placeholder) => isaspec::Term::Placeholder(
                    self.syntax_placeholder(placeholder, operands)
                        .within(*placeholder)?,
                ),
                asmtemplate::Term::Optional(template) => {
                    match self.presence_placeholder(template, operands)? {
                        // Write a group whose presence the encoding records as its
                        // operand's placeholder, which spells the whole group.
                        Some(placeholder) => isaspec::Term::Placeholder(placeholder),
                        None => isaspec::Term::Optional(Optional {
                            terms: self.syntax_terms(&template.terms, operands)?,
                        }),
                    }
                }
                asmtemplate::Term::Alternation(choices) => {
                    isaspec::Term::Placeholder(match Alternation::from_choices(choices) {
                        Some(Alternation::NamedNumber(number)) => self
                            .syntax_placeholder(number.named, operands)
                            .within(number.named)?,
                        Some(Alternation::SelectedRegister(registers)) => {
                            self.syntax_selected_register(registers, operands)?
                        }
                        None => fail!("`{term}` has no operand"),
                    })
                }
            });
        }
        Ok(syntax)
    }

    /// A group as the placeholder of the operand that records whether it is
    /// written, or `None` where no operand directly in it does.
    ///
    /// The placeholder spells the whole group, and the operand's `Absent`
    /// variant spells nothing: `LDRB_32BL_ldst_regoff`'s `{, LSL <amount>}` is
    /// `amount`, spelled `, lsl #0` or nothing.
    fn presence_placeholder(
        &self,
        group: &asmtemplate::Template,
        operands: &Operands,
    ) -> Result<Option<isaspec::Placeholder>> {
        for term in &group.terms {
            // Find an operand directly in the group with an `Absent` variant.
            let asmtemplate::Term::Placeholder(placeholder) = term else {
                continue;
            };
            if self.is_width_specifier(placeholder)? {
                continue;
            }
            let operand = operands.named_by(placeholder).within(*placeholder)?;
            let OperandKind::Enum(enumerable) = &operand.kind else {
                continue;
            };
            if !enumerable.has_absent() {
                continue;
            }

            // Spell the group for each variant: the group with the variant's
            // text in its placeholder's place, or nothing for `Absent`.
            let mut rows = Vec::new();
            for variant in &enumerable.variants {
                let text = match &variant.spelling {
                    VariantSpelling::Text(written) => {
                        let spelled = group.substitute(placeholder, &written.text);
                        let Some(text) = spelled.literal_text() else {
                            fail!(
                                "the group `{group}` holds more than text and `{}`",
                                operand.symbol
                            );
                        };
                        normalize_text(&text)
                    }
                    VariantSpelling::Absent => String::new(),
                };
                rows.push(SpellingRow {
                    variant: variant.ident().to_string(),
                    text,
                });
            }
            return Ok(Some(isaspec::Placeholder {
                symbol: operand.symbol.name().to_string(),
                field: operand.ir_name(),
                spelling: Spelling::Table(SpellingTable { rows }),
            }));
        }
        Ok(None)
    }

    /// The syntax of a placeholder.
    fn syntax_placeholder(
        &self,
        placeholder: &Placeholder,
        operands: &Operands,
    ) -> Result<isaspec::Placeholder> {
        let operand = operands.named_by(placeholder)?;
        let spelling = match &operand.kind {
            OperandKind::Register(register) => {
                let RegisterForm::Name(file) = register.form else {
                    fail!("register number with no width specifier before it");
                };
                Spelling::Register(RegisterSpelling {
                    file: FileChoice::Fixed(FixedFile { file: file.name() }),
                })
            }
            OperandKind::Enum(enumerable) => Spelling::Table(enumerable.table()?),
            OperandKind::Immediate(_) | OperandKind::SplitImmediate(_) => Spelling::Value,
        };
        Ok(isaspec::Placeholder {
            symbol: operand.symbol.name().to_string(),
            field: operand.ir_name(),
            spelling,
        })
    }

    /// The syntax of the register number after a width specifier.
    fn syntax_register_number(
        &self,
        specifier: &Placeholder,
        number: &Placeholder,
        operands: &Operands,
    ) -> Result<isaspec::Placeholder> {
        // Find the register operand.
        let operand = operands.named_by(number)?;
        let OperandKind::Register(register) = &operand.kind else {
            fail!(
                "`{}` after the width specifier is not a register",
                operand.symbol
            );
        };
        if let RegisterForm::Name(_) = register.form {
            fail!(
                "`{}` after the width specifier is not a register number",
                operand.symbol
            );
        }

        // Choose its register file by the operand the specifier is keyed on.
        let file = self.file_choice(specifier, register, operands)?;
        Ok(isaspec::Placeholder {
            symbol: operand.symbol.name().to_string(),
            field: operand.ir_name(),
            spelling: Spelling::Register(RegisterSpelling { file }),
        })
    }

    /// The register file a width specifier chooses, by the operand occupying
    /// the field its table is keyed on.
    fn file_choice(
        &self,
        specifier: &Placeholder,
        register: &RegisterOperand,
        operands: &Operands,
    ) -> Result<FileChoice> {
        // Find the operand occupying the field the specifier is keyed on:
        // `ADD_64_addsub_ext`'s `extend` on `option`, or
        // `TBZ_only_testbranch`'s `imm` on `b5`.
        let table = self.value_table(specifier)?;
        let [key] = table.fields.as_slice() else {
            fail!("value table keyed on {} fields", table.fields.len());
        };
        let Some(owner) = operands.occupying(key).next() else {
            unsupported!(
                Shape::WidthSpecifier,
                "keyed on `{key}`, which no operand occupies"
            );
        };

        // Choose by each variant of an enum, or by one bit of an immediate.
        match &owner.kind {
            OperandKind::Enum(enumerable) => Ok(FileChoice::Table(file_table(
                table, key, register, owner, enumerable,
            )?)),
            OperandKind::Immediate(immediate) => Ok(FileChoice::Bit(file_bit(
                table, key, register, owner, immediate,
            )?)),
            OperandKind::Register(_) | OperandKind::SplitImmediate(_) => unsupported!(
                Shape::WidthSpecifier,
                "keyed on `{key}`, which `{}` occupies",
                owner.symbol
            ),
        }
    }

    /// The syntax of a register written in either of its widths, its file
    /// chosen by the enum operand whose field selects the width.
    fn syntax_selected_register(
        &self,
        [placeholder, _]: [&Placeholder; 2],
        operands: &Operands,
    ) -> Result<isaspec::Placeholder> {
        // Find the register the choices name, `m`.
        let Notation::Symbol(symbol) = &placeholder.notation else {
            fail!("literal placeholder in a choice");
        };
        let operand = operands.named(&choice_symbol(symbol)?)?;
        let OperandKind::Register(RegisterOperand {
            form: RegisterForm::Selected(selection),
            ..
        }) = &operand.kind
        else {
            fail!(
                "`{}` is not a register whose width is selected",
                operand.symbol
            );
        };

        // Find the enum operand occupying the selecting field, `extend` on
        // `option`.
        let Some(owner) = operands.occupying(&selection.field).next() else {
            unsupported!(
                Shape::Alternation,
                "selected by `{}`, which no operand occupies",
                selection.field
            );
        };
        let OperandKind::Enum(enumerable) = &owner.kind else {
            unsupported!(
                Shape::Alternation,
                "selected by `{}`, which `{}` occupies",
                selection.field,
                owner.symbol
            );
        };

        // Give each variant the file of the view its value selects: `Uxtw`
        // and `Sxtw` print `w3`, `Lsl` and `Sxtx` `x3`.
        let mut rows = Vec::new();
        for variant in &enumerable.variants {
            rows.push(FileRow {
                variant: variant.ident().to_string(),
                file: selection.file(variant.value).name(),
            });
        }
        Ok(isaspec::Placeholder {
            symbol: operand.symbol.name().to_string(),
            field: operand.ir_name(),
            spelling: Spelling::Register(RegisterSpelling {
                file: FileChoice::Table(FileTable {
                    field: owner.ir_name(),
                    rows,
                }),
            }),
        })
    }

    /// The value table a placeholder's explanation defines.
    fn value_table(&self, placeholder: &Placeholder) -> Result<&Definition> {
        let ExplanationKind::Definition(definition) = &self.explanation(placeholder)?.kind else {
            fail!("explanation has no value table");
        };
        Ok(definition)
    }

    /// Reports whether a placeholder is a width specifier.
    fn is_width_specifier(&self, placeholder: &Placeholder) -> Result<bool> {
        let ExplanationKind::Definition(table) = &self.explanation(placeholder)?.kind else {
            return Ok(false);
        };
        Ok(table_intro(table) == Some(prose::TableIntro::WidthSpecifier))
    }

    /// Reports whether a placeholder is an element's index.
    fn is_element_index(&self, placeholder: &Placeholder) -> Result<bool> {
        let ExplanationKind::Definition(table) = &self.explanation(placeholder)?.kind else {
            return Ok(false);
        };
        Ok(table_intro(table) == Some(prose::TableIntro::ElementIndex))
    }

    /// Reports whether a placeholder is an element size that has an index
    /// table.
    fn is_element(&self, placeholder: &Placeholder) -> Result<bool> {
        let explanation = self.explanation(placeholder)?;
        let (ExplanationKind::Definition(sizes), Some(encodedin)) =
            (&explanation.kind, &explanation.encodedin)
        else {
            return Ok(false);
        };
        Ok(self
            .element_indexes(sizes, &encoded_fields(encodedin)?)?
            .is_some())
    }
}

/// The field of the encoding struct named `name`.
pub(crate) fn encoding_field<'a>(
    layout: &'a Encoding,
    name: &str,
) -> anyhow::Result<&'a EncodingField> {
    layout
        .field(name)
        .with_context(|| format!("no encoding field named `{name}`"))
}

/// The one whole field a register or a value table is encoded in.
fn one_field(encodedin: &Expr) -> Result<&str> {
    if let Some([field]) = encodedin.fields().as_deref() {
        return Ok(field);
    }
    unsupported!(Shape::FieldExpression, "encoded in `{encodedin}`");
}

/// The whole fields an operand's encoding expression names, most
/// significant first.
fn encoded_fields(encodedin: &Expr) -> Result<Vec<&str>> {
    let Some(fields) = encodedin.fields() else {
        unsupported!(Shape::FieldExpression, "encoded in `{encodedin}`");
    };
    Ok(fields)
}

/// The field of the encoding struct that is the whole diagram field `name`.
///
/// Every bit must be `x`: `ADR_only_pcreladdr` gives `immhi` and `immlo` as
/// `x`s, so `<label>` fills both. A diagram field with a fixed or should-be
/// bit is unsupported.
fn free_field<'a>(layout: &'a Encoding, name: &str) -> Result<&'a EncodingField> {
    let Some(segment) = layout.segment(name) else {
        fail!("field `{name}` is not in the register diagram");
    };
    match segment.as_field() {
        Some(field) if field.value.as_pattern().is_unconstrained() => Ok(field),
        Some(_) | None => unsupported!(
            Shape::PartlyFixedField,
            "field `{name}` is `{}`",
            segment.pattern()?
        ),
    }
}

/// A diagram field a value table is keyed on.
///
/// Every bit is free, as `ADD_64_addsub_shift`'s `shift` at `xx`, or the
/// encoding fixes some and several fields hold the rest, as
/// `PRFM_P_ldst_regoff`'s `option` at `x1x`. Any other diagram field is
/// unsupported.
fn table_segment<'a>(layout: &'a Encoding, name: &str) -> Result<&'a Segment> {
    let Some(segment) = layout.segment(name) else {
        fail!("field `{name}` is not in the register diagram");
    };
    let supported = match segment {
        Segment::Field(field) => field.value.as_pattern().is_unconstrained(),
        // With one field around fixed bits, the table would be keyed on a
        // field the encoding struct does not have.
        Segment::Concat(concat) => {
            let fields = concat.fields();
            fields.len() > 1
                && fields
                    .iter()
                    .all(|field| field.value.as_pattern().is_unconstrained())
        }
        Segment::Fixed(_) => false,
    };
    if !supported {
        unsupported!(
            Shape::PartlyFixedField,
            "field `{name}` is `{}`",
            segment.pattern()?
        );
    }
    Ok(segment)
}

/// The field of the encoding struct an operand encoded in the diagram field
/// `name` fills.
///
/// Where every bit of the diagram field is `x`, that is the field itself.
/// Where its bits are zeros above `x`s, it is the field of the `x`s, which
/// has the same value: `MOVK_32_movewide` gives `hw` as `0x`, so `<shift>`,
/// encoded in `hw`, fills `hw_0`. Any other diagram field is unsupported,
/// such as `imm5` at `x1000` in `UMOV_asimdins_X_x`.
fn filled_field<'a>(layout: &'a Encoding, name: &str) -> Result<&'a EncodingField> {
    let Some(segment) = layout.segment(name) else {
        fail!("field `{name}` is not in the register diagram");
    };
    match segment.value_field() {
        Some(field) if field.value.as_pattern().is_unconstrained() => Ok(field),
        Some(_) | None => unsupported!(
            Shape::PartlyFixedField,
            "field `{name}` is `{}`",
            segment.pattern()?
        ),
    }
}

/// Check the encoding fixes the bit selecting a register choice, to the
/// value that selects it.
///
/// A free bit would leave the register's width to the word, which only an
/// alternation of the two choices writes.
fn check_fixed_choice(choice: &prose::RegisterChoice, layout: &Encoding) -> Result<()> {
    let Some(segment) = layout.segment(&choice.field) else {
        fail!("field `{}` is not in the register diagram", choice.field);
    };
    match segment.pattern()?.bit(choice.choice_bit) {
        Some(Bit::Zero) if choice.value == 0 => Ok(()),
        Some(Bit::One) if choice.value == 1 => Ok(()),
        Some(Bit::Zero | Bit::One) => fail!(
            "`{}<{}>` is fixed at the value that does not select the register",
            choice.field,
            choice.choice_bit
        ),
        Some(Bit::Any | Bit::ShouldBeZero | Bit::ShouldBeOne) => unsupported!(
            Shape::UnknownOperand,
            "a register selected by `{}<{}>`, which the encoding leaves free",
            choice.field,
            choice.choice_bit
        ),
        None => fail!("field `{}` has no bit {}", choice.field, choice.choice_bit),
    }
}

/// The segment for one box of the register diagram.
///
/// A box the encoding fixes is a fixed slice, and a named box it leaves free
/// a field. A named box it partly fixes is the slices it concatenates.
fn box_segment(field_setting: &FieldSetting) -> Result<Segment> {
    // Read the box's name, position and pattern.
    let name = field_setting.field.name.as_deref();
    let shift = field_setting.field.shift().context("field position")?;
    let lsb = u8::try_from(shift).context("field position")?;
    let value = match setting_pattern(&field_setting.setting) {
        Ok(value) => value,
        Err(error) => unsupported!(
            Shape::UnconvertedSetting,
            "field `{}`: {error}",
            name.unwrap_or("<unnamed>")
        ),
    };

    // Take a box whose bits are all pinned as fixed.
    if value.is_fixed() {
        return Ok(Segment::Fixed(FixedSlice {
            lsb,
            name: name.map(str::to_string),
            value: value.try_into()?,
        }));
    }

    // Require a name for a box the encoding varies.
    let Some(name) = name else {
        fail!("the unnamed field at bit {lsb} is `{value}`, which the encoding varies");
    };

    // Take a box the encoding leaves free as a field.
    if value.is_free() {
        return Ok(Segment::Field(EncodingField {
            lsb,
            name: name.to_string(),
            value: value.try_into()?,
            declared_ty: setting_type(&field_setting.setting)?,
        }));
    }

    // Take a box the encoding partly fixes as the slices it concatenates.
    Ok(Segment::Concat(Concat {
        name: name.to_string(),
        slices: split_field(name, lsb, &value)?,
    }))
}

/// Split a diagram field the encoding partly fixes into slices.
///
/// Each run of fixed bits becomes a fixed slice and each run of free bits a
/// field, most significant first. A field is named for the diagram field and
/// the bit within it where its run starts, as deriving semantics names its
/// parameters: `MOVK_32_movewide`'s `hw` at `0x` splits into `0` and `hw_0`,
/// and `EXTR_32_extract`'s `imms` at `0xxxxx` into `0` and `imms_0`.
fn split_field(name: &str, lsb: u8, value: &BitPattern) -> anyhow::Result<Vec<Slice>> {
    let bits = value.bits();
    let mut slices = Vec::new();
    let mut low = bits.len();
    for run in bits.chunk_by(|left, right| left.is_fixed() == right.is_fixed()) {
        low -= run.len();
        let pattern = BitPattern::from_bits(run.to_vec())?;
        let run_lsb = u8::try_from(usize::from(lsb) + low)?;
        slices.push(if pattern.is_fixed() {
            Slice::Fixed(FixedSlice {
                lsb: run_lsb,
                name: None,
                value: pattern.try_into()?,
            })
        } else {
            Slice::Field(EncodingField {
                lsb: run_lsb,
                name: format!("{name}_{low}"),
                value: pattern.try_into()?,
                declared_ty: None,
            })
        });
    }
    Ok(slices)
}

/// The declared type an operand gives the field it occupies.
///
/// Only an immediate with bounded values gives one: the field holds the
/// value unchanged and shares its bound.
fn declared_type(operand: &Operand) -> Option<SegmentType> {
    match &operand.kind {
        OperandKind::Immediate(ImmediateOperand { values, .. }) => match values {
            Primitive::Bounded(bounded) => Some(SegmentType::from(bounded.clone())),
            Primitive::Bits(_) | Primitive::Progression(_) => None,
        },
        OperandKind::Register(_) | OperandKind::Enum(_) | OperandKind::SplitImmediate(_) => None,
    }
}

/// Check a field no operand occupies is all should-be.
fn check_unoccupied(field: &str, value: &BitPattern) -> anyhow::Result<()> {
    if value.has_unconstrained_bit() {
        bail!("field `{field}` is free and no operand occupies it");
    }
    if value.recommended().is_none() {
        bail!("field `{field}` is `{value}`, which no operand occupies and is not all should-be");
    }
    Ok(())
}

/// The symbol of the register an alternation's choice names, less its width
/// letter: `<m>` for `<Wm>`.
fn choice_symbol(symbol: &Symbol) -> Result<Symbol> {
    let Some(name) = symbol.name().strip_prefix(['W', 'X']) else {
        fail!("choice `{symbol}` has no width letter");
    };
    Ok(Symbol::new(name)?)
}

/// The register file for each variant of the enum operand a width specifier
/// is keyed on.
fn file_table(
    table: &Definition,
    key: &str,
    register: &RegisterOperand,
    owner: &Operand,
    enumerable: &EnumOperand,
) -> Result<FileTable> {
    // Check the table has no closing statement.
    if let Some(after) = &table.after {
        unsupported!(
            Shape::WidthSpecifier,
            "closing statement \"{}\"",
            after.text()
        );
    }

    // Give each variant the file its row's width letter names.
    let mut rows = Vec::new();
    for variant in &enumerable.variants {
        let value = enumerable.key.column_value(key, variant.value)?;
        let file = row_file(table, register.class(), value)?;
        rows.push(FileRow {
            variant: variant.ident().to_string(),
            file: file.name(),
        });
    }
    Ok(FileTable {
        field: owner.ir_name(),
        rows,
    })
}

/// The register file a width specifier chooses by one bit of an immediate:
/// `TBZ_only_testbranch`'s `<R>` on `b5`, bit 5 of its bit number.
fn file_bit(
    table: &Definition,
    key: &str,
    register: &RegisterOperand,
    owner: &Operand,
    immediate: &ImmediateOperand,
) -> Result<FileBit> {
    // Find the key's bits in the immediate's value, and check it is one bit.
    let Some(bits) = immediate.bits(key) else {
        fail!("`{key}` is not a field of `{}`", owner.symbol);
    };
    if bits.len() != 1 {
        unsupported!(
            Shape::WidthSpecifier,
            "keyed on `{key}`, {} bits of `{}`",
            bits.len(),
            owner.symbol
        );
    }

    // Check the closing statement, if any, says only which letter an
    // assembler accepts.
    if let Some(statement) = closing_statement(table)?
        && statement != prose::ClosingStatement::WSpecifierPermitted
    {
        unsupported!(Shape::WidthSpecifier, "closing statement {statement:?}");
    }

    // Read the view each value of the bit selects: `W` at 0 and `X` at 1.
    let clear = row_file(table, register.class(), 0)?;
    let set = row_file(table, register.class(), 1)?;
    Ok(FileBit {
        field: owner.ir_name(),
        bit: bits.start,
        clear: clear.name(),
        set: set.name(),
    })
}

/// The file of a `class` register a width specifier's table gives one value
/// of its key: `TBZ_only_testbranch`'s `W` for `b5` at 0.
///
/// The table is keyed on one field.
fn row_file(table: &Definition, class: RegisterClass, value: u32) -> Result<RegisterFile> {
    // Find the one row the value matches.
    let mut matching = Vec::new();
    for case in &table.cases {
        let [pattern] = case.patterns.as_slice() else {
            unreachable!("a row has one pattern per keyed field");
        };
        if pattern.matches(value) {
            matching.push(case);
        }
    }
    let [row] = matching.as_slice() else {
        fail!("{} rows match the value {value}", matching.len());
    };

    // Read its width letter.
    let CaseSymbol::Symbol(letter) = &row.symbol else {
        fail!("the row matching the value {value} has no one symbol");
    };
    Ok(class
        .file_of_letter(letter)
        .with_context(|| format!("width `{letter}` at the value {value}"))?)
}

/// A row of a value table and the value it gives.
struct RowValue<'t> {
    case: &'t Case,
    value: u32,
}

/// The value each row of a value table gives.
///
/// A row's value is its patterns concatenated, one for each diagram field the
/// table is keyed on. Rows keep their order, and reserved rows are left out.
fn row_values<'t>(table: &'t Definition, key: &TableKey) -> Result<Vec<RowValue<'t>>> {
    // Check the table is keyed on the key's diagram fields.
    let columns = key.column_names()?;
    if table.fields != columns {
        fail!(
            "value table is keyed on {:?}, not {:?}",
            table.fields,
            columns
        );
    }

    // Read each row's patterns as one over the key.
    let pattern = key.pattern()?;
    let mut rows: Vec<RowValue> = Vec::new();
    for case in &table.cases {
        // Leave out a reserved row.
        if case.symbol == CaseSymbol::Reserved {
            continue;
        }

        // Read one value, once, with the bits the encoding fixes.
        let bits = key.row_pattern(case)?;
        if !bits.is_fixed() {
            unsupported!(Shape::ValueTable, "pattern `{bits}`");
        }
        let value = u32::try_from(bits.value()).context("value-table row wider than 32 bits")?;
        if !pattern.matches(value.into()) {
            unsupported!(Shape::PartlyFixedField, "row {value:#b} is not `{pattern}`");
        }
        if rows.iter().any(|seen| seen.value == value) {
            fail!("pattern `{bits}` appears twice");
        }
        rows.push(RowValue { case, value });
    }
    Ok(rows)
}

/// A variant for each row of a value table.
fn row_variants(symbol: &str, table: &Definition, key: &TableKey) -> Result<Vec<EnumVariant>> {
    // Read the value each row gives.
    let rows = row_values(table, key)?;

    // Check the rows list every value the operand takes.
    check_rows_complete(table)?;

    // Make each row a variant with its value and its text.
    let mut variants = Vec::new();
    for row in rows {
        let spelling = row_spelling(&row.case.symbol)?;
        variants.push(EnumVariant::new(symbol, row.value, spelling)?);
    }
    Ok(variants)
}

/// A variant for each size and index of a vector element written
/// `<Ts>[<index>]`.
///
/// The size and index tables have the same rows. A size row leaves some bits
/// free, and the matching index cell says those bits hold the index. In
/// `UMOV_asimdins_W_w`, row `xx100` is `S` with index `UInt(imm5[4:3])`, giving
/// `S0` to `S3`.
fn element_variants(
    symbol: &str,
    sizes: &Definition,
    indexes: &Definition,
    key: &TableKey,
) -> Result<Vec<EnumVariant>> {
    // Check both tables list every value.
    check_rows_complete(sizes)?;
    check_rows_complete(indexes)?;

    // Check the tables are keyed on the key's fields, with the same number of
    // rows.
    let columns = key.column_names()?;
    if sizes.fields != columns || indexes.fields != columns {
        fail!(
            "element tables are keyed on {:?} and {:?}",
            sizes.fields,
            indexes.fields
        );
    }
    if sizes.cases.len() != indexes.cases.len() {
        fail!(
            "element size and index tables have {} and {} rows",
            sizes.cases.len(),
            indexes.cases.len()
        );
    }
    let key_pattern = key.pattern()?;
    let mut variants: Vec<EnumVariant> = Vec::new();
    for (size, index) in sizes.cases.iter().zip(&indexes.cases) {
        let pattern = key.row_pattern(size)?;
        let index_pattern = key.row_pattern(index)?;
        if pattern != index_pattern {
            fail!("element size row `{pattern}` and index row `{index_pattern}` differ");
        }

        // Leave out a row reserved in both.
        match (&size.symbol, &index.symbol) {
            (CaseSymbol::Reserved, CaseSymbol::Reserved) => continue,
            (CaseSymbol::Reserved, _) | (_, CaseSymbol::Reserved) => {
                fail!("element row `{pattern}` is reserved in one table only");
            }
            _ => {}
        }

        // Read the index bits and check they are the row's free bits.
        let (high, low) = index_bits(&index.symbol, &columns)?;
        let mask = ((1 << (high - low + 1)) - 1) << low;
        let free = !pattern.mask() & ((1 << pattern.width()) - 1);
        if mask != free {
            fail!("index bits {mask:#b} are not the free bits of `{pattern}`");
        }

        // Make a variant for each index: `S[0]` to `S[3]`.
        let letter = row_spelling(&size.symbol)?;
        let fixed = u32::try_from(pattern.value()).context("element row wider than 32 bits")?;
        for n in 0..1 << (high - low + 1) {
            let value = fixed | (n << low);
            if !key_pattern.matches(value.into()) {
                unsupported!(
                    Shape::PartlyFixedField,
                    "element {value:#b} is not `{key_pattern}`"
                );
            }
            if variants.iter().any(|seen| seen.value == value) {
                fail!("element value {value:#b} appears twice");
            }
            variants.push(EnumVariant::new(symbol, value, &format!("{letter}[{n}]"))?);
        }
    }
    Ok(variants)
}

/// The highest and lowest bit an element index cell gives.
///
/// `UInt(imm5[4:1])` gives 4 and 1. The slice must be of the field the table
/// is keyed on.
fn index_bits(symbol: &CaseSymbol, columns: &[&str]) -> Result<(u8, u8)> {
    // Parse the cell and check it is `UInt` of one slice.
    let CaseSymbol::Symbol(cell) = symbol else {
        fail!("an element index cell is not one symbol");
    };
    let Ok(Expr::Call(Call { function, argument })) = cell.parse::<Expr>() else {
        unsupported!(Shape::ValueTable, "index cell `{cell}`");
    };
    let (Expr::Part(Part::Slice(slice)), "UInt") = (argument.as_ref(), function.as_str()) else {
        unsupported!(Shape::ValueTable, "index cell `{cell}`");
    };

    // Check it is in the field the tables are keyed on.
    if [slice.name.as_str()] != columns {
        fail!("index cell `{cell}` is not in {columns:?}");
    }
    match slice.bits {
        SliceBits::Bit(bit) => Ok((bit, bit)),
        SliceBits::Range { hi, lo } => Ok((hi, lo)),
    }
}

/// The intro a value table opens with.
///
/// `None` for an intro the grammar does not recognise.
fn table_intro(table: &Definition) -> Option<prose::TableIntro> {
    prose::parse_table_intro(&table.intro.text())
}

/// The closing statement a value table's rows end with, if any.
///
/// A statement the grammar does not recognise is unsupported, since it may
/// change what the rows mean.
fn closing_statement(table: &Definition) -> Result<Option<prose::ClosingStatement>> {
    let Some(after) = &table.after else {
        return Ok(None);
    };
    let text = after.text();
    let Some(statement) = prose::parse_closing_statement(&text)? else {
        unsupported!(Shape::Prose, "{text}");
    };
    Ok(Some(statement))
}

/// Check a value table's rows list every value its field takes.
///
/// The closing statement may prefer one spelling to another, as the
/// extended-register add's does. One saying to write other values as a
/// number, as `PRFM`'s does, is unsupported.
fn check_rows_complete(table: &Definition) -> Result<()> {
    match closing_statement(table)? {
        None
        | Some(
            prose::ClosingStatement::PreferredLsl | prose::ClosingStatement::WSpecifierPermitted,
        ) => Ok(()),
        Some(prose::ClosingStatement::OtherEncodings(other)) => {
            unsupported!(
                Shape::ValueTable,
                "other values are written as `{}`",
                other.symbol
            );
        }
    }
}

/// Select a name for a value table's IR type based on its symbol link.
fn enum_type_name(link: &str) -> Option<&'static str> {
    // This is a curated set of type names. The goal is to provide meaningful
    // names that would make sense to an assembly programmer reading the MRA
    // documentation. However, the challenge is that there are many overlapping
    // value tables with slightly different sets of allowed variants. For
    // example, the shift on `AND_64_log_shift` may be LSL, LSR, ASR or ROR,
    // while `ADD_64_addsub_shift` does not allow ROR. Since we want to make
    // invalid encodings unrepresentable, we need names for many similar but not
    // identical value tables.
    //
    // In these cases, we try to reserve the natural name for the widest value
    // table. Value tables covering a subset will get a longer name to
    // disambiguate. So AND's table is `Shift`, and ADD's is `AddsubShift`.
    Some(match link {
        "cond_option" => "Cond",
        "shift_option__3" => "Shift",
        "shift_option__2" => "AddsubShift",
        "shift_option" => "ImmShift",
        "extend_option__5" | "extend_option__6" | "extend_option__7" | "extend_option__8" => {
            "Extend"
        }
        "extend_option__3" => "IndexExtend",
        // The byte forms' index extend: `IndexExtend` with no `LSL` row.
        "extend_option" => "ByteIndexExtend",
        // The index amount tables differ only in their nonzero amount (`#1`,
        // `#2`, `#3`, `#4`), so we name each for it.
        "amount_option__2" => "IndexAmount1",
        "amount_option__4" => "IndexAmount2",
        "amount_option__6" => "IndexAmount3",
        "amount_option" => "IndexAmount4",
        // The byte forms' amount is always `#0`, written or not.
        "amount" => "IndexAmount0",
        // The prefetch operation tables name the same values but for 24, which
        // is IR on the unsigned-offset form alone.
        "Rt_prfop" => "PrefetchOp",
        "Rt_prfop__3" => "PrefetchOpIr",
        // The arrangements of byte lanes, `8B` and `16B`, as `CNT_asimdmisc_R`
        // writes them.
        "T_option__21" => "ByteArrangement",
        // The arrangements of `ADDV_asimdall_only` and its siblings span three
        // element sizes. The name is Arm's for their class, "Advanced SIMD
        // across lanes".
        "T_option__3" => "AcrossLanesArrangement",
        // `UMOV_asimdins_W_w` moves a byte, halfword or word element to a
        // 32-bit register. Each variant is a size and an index.
        "Ts_option__3" => "ElementBhs",
        _ => return None,
    })
}

/// The spelling a value-table row's variant is named and printed by.
///
/// Heuristic: of several, the last. Every row with two spellings in the
/// release is `LSL|UXTW` or `LSL|UXTX`, and each has a "must be" sentence
/// naming the last.
fn row_spelling(symbol: &CaseSymbol) -> Result<&str> {
    match symbol {
        CaseSymbol::Reserved => fail!("a reserved row has no spelling"),
        CaseSymbol::Symbol(spelling) => Ok(spelling),
        CaseSymbol::Alternatives(spellings) => Ok(spellings.last().expect("two or more spellings")),
    }
}

/// Normalize MRA text to lowercase with runs of spaces collapsed.
fn normalize_text(text: &str) -> String {
    let mut normalized = String::with_capacity(text.len());
    for c in text.chars() {
        if c == ' ' && normalized.ends_with(' ') {
            continue;
        }
        normalized.push(c.to_ascii_lowercase());
    }
    normalized
}

/// The identifier of a value-table row's variant, from its spelling.
///
/// The spelling is normalised to UpperCamelCase: `LSL` is `Lsl` and `LSL
/// #12` is `Lsl12`. A bare immediate takes the operand's symbol as a
/// prefix: `#3` under `<amount>` is `Amount3`. An arrangement, a lane count
/// then an element letter, puts the letter first: `8B` is `B8`.
fn variant_ident(symbol: &str, spelling: &str) -> Result<String> {
    // Prefix a bare immediate with the symbol.
    if let Some(digits) = spelling.strip_prefix('#')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
    {
        return Ok(format!("{}{digits}", symbol.to_upper_camel_case()));
    }

    // Name an arrangement element first: `8B` is `B8`.
    if let Ok(arrangement) = spelling.parse::<Arrangement>() {
        return Ok(arrangement.ident());
    }

    // Normalise any other spelling.
    let ident = spelling.to_upper_camel_case();
    if !ident.starts_with(|c: char| c.is_ascii_alphabetic()) {
        unsupported!(Shape::ValueTable, "symbol `{spelling}`");
    }
    Ok(ident)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_ident_examples() {
        assert_eq!(variant_ident("shift", "LSL").unwrap(), "Lsl");
        assert_eq!(variant_ident("shift", "LSR").unwrap(), "Lsr");
        assert_eq!(variant_ident("shift", "ASR").unwrap(), "Asr");
        assert_eq!(variant_ident("shift", "ROR").unwrap(), "Ror");
        assert_eq!(variant_ident("shift", "LSL #0").unwrap(), "Lsl0");
        assert_eq!(variant_ident("shift", "LSL #12").unwrap(), "Lsl12");
        assert_eq!(variant_ident("amount", "#0").unwrap(), "Amount0");
        assert_eq!(variant_ident("amount", "#3").unwrap(), "Amount3");
        assert_eq!(variant_ident("T", "8B").unwrap(), "B8");
        assert_eq!(variant_ident("T", "16B").unwrap(), "B16");
        assert_eq!(variant_ident("T", "1D").unwrap(), "D1");
    }
}
