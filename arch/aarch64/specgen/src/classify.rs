//! Classification of MRA encodings.
//!
//! The specification and its mappings are both built from a
//! classification.

use std::slice;

use anyhow::{Context, bail};
use heck::{ToSnakeCase, ToUpperCamelCase};
use indexmap::IndexMap;
use isaspec::{
    BitPattern, Concat, Encoding, EncodingField, FileChoice, FileRow, FileTable, FixedFile,
    FixedSlice, NumberName, NumberSpelling, Optional, Primitive, RegisterSpelling, Segment,
    SegmentType, Slice, Spelling, SpellingRow, SpellingTable, Text,
};
use itertools::Itertools;
use mra::encodedin::EncodedIn;
use mra::spec::{
    Account, Case, CaseSymbol, Definition, Explanation, ExplanationKind, FieldSetting,
    FieldSettings, InstFormSect, Notation, Placeholder, Symbol,
};

use crate::asmtemplate;
use crate::convert::setting_pattern;
use crate::prose;
use crate::registers::{RegisterClass, RegisterWidth, register_file_name};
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
    pub class: RegisterClass,
    pub field: String,
    pub form: RegisterForm,
}

/// The form a register operand's symbol takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegisterForm {
    /// Its name, such as `<Xn|SP>`.
    Name(RegisterWidth),
    /// Its number, such as `<m>`.
    Number,
    /// Its name, in the width one bit of another operand's field selects,
    /// such as `(<Wm>|<Xm>)`.
    Selected(WidthSelection),
}

/// A register's width, selected by one bit of another operand's field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WidthSelection {
    /// The field holding the choice bit, such as `option`.
    pub field: String,
    /// The choice bit's position in the field.
    pub choice_bit: u8,
    /// The width when the bit is 0.
    pub clear: RegisterWidth,
    /// The width when the bit is 1.
    pub set: RegisterWidth,
}

impl WidthSelection {
    /// The width a value of the field selects.
    fn width(&self, value: u32) -> RegisterWidth {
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
    pub field: String,
}

/// One variant of an enum operand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnumVariant {
    pub ident: String,
    /// The field value that encodes it.
    pub value: u32,
    /// The text it prints as.
    pub text: String,
}

/// An immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateOperand {
    pub field: String,
    /// The values the assembly programmer may write.
    pub values: Primitive,
    pub form: ImmediateForm,
}

/// The form an immediate operand's symbol takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImmediateForm {
    /// Its value, such as `<pimm>`.
    Value,
    /// Its value, by name where a table gives one, such as
    /// `(<prfop>|#<imm5>)`.
    Named(NumberSpelling),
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

/// An encoding's operands in assembly-template order.
#[derive(Debug)]
pub struct Operands(Vec<Operand>);

impl Operands {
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

/// The IR name of the split-immediate part occupying `field`.
pub(crate) fn part_name(field: &str) -> String {
    field.to_snake_case()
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
    /// The source of each field of the encoding struct, by field name.
    pub sources: IndexMap<String, Source>,
    /// The assembly template's syntax terms.
    pub terms: Vec<isaspec::Term>,
}

impl Classification {
    /// The source of the field of the encoding struct named `field`.
    pub fn source(&self, field: &str) -> anyhow::Result<&Source> {
        self.sources
            .get(field)
            .with_context(|| format!("no source for field `{field}`"))
    }
}

/// The source of an encoding field's value.
#[derive(Debug)]
pub enum Source {
    /// An IR field taken directly.
    Direct(String),
    /// An IR field encoded by a mapping.
    Mapped(Mapped),
    /// One part of a split IR field.
    Part(String),
    /// The field's recommended value according to should-be bits.
    Recommended,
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
    class: RegisterClass,
    /// The field the register is encoded in.
    field: String,
    /// The width the choice writes it in.
    width: RegisterWidth,
    /// The condition its prose states for selecting it.
    condition: prose::RegisterChoice,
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
        let parsed = asmtemplate::parse(template).within(template)?;

        // Classify the operands in the order the template names them.
        let operands = Operands(self.operands(&parsed.terms, &layout)?);

        // Classify the template's terms.
        let terms = self
            .syntax_terms(&parsed.terms, &operands)
            .within(template)?;

        // Source each field from the operand occupying it, and give it the type
        // the operand declares.
        //
        // A field is occupied by one operand, or by none where its bits are
        // all should-be.
        let mut sources = IndexMap::new();
        for field in layout.fields_mut() {
            let source = match operands.occupant(&field.name)? {
                Some(operand) => {
                    field.declared_ty = declared_type(operand);
                    operand_source(operand, &field.name)
                }
                None => unoccupied_source(&field.name, field.value.as_pattern())?,
            };
            if sources.insert(field.name.clone(), source).is_some() {
                fail!("field `{}` appears twice", field.name);
            }
        }
        Ok(Classification {
            name: self.encoding.name.clone(),
            operands,
            layout,
            sources,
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
        if (&first.symbol, first.class, &first.field)
            != (&second.symbol, second.class, &second.field)
        {
            unsupported!(Shape::Alternation, "choices name different registers");
        }

        // Check one bit selects between them, `option<0>`.
        let (a, b) = (&first.condition, &second.condition);
        if (&a.field, a.choice_bit) != (&b.field, b.choice_bit) || a.value == b.value {
            fail!("choices are not selected by the two values of one bit");
        }
        let (clear, set) = if a.value == 0 {
            (first.width, second.width)
        } else {
            (second.width, first.width)
        };

        Ok(Operand {
            symbol: first.symbol,
            kind: OperandKind::Register(RegisterOperand {
                class: first.class,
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
        // Classify the choice as a register named with its width: `<Wm>` as a
        // 32-bit register in `Rm`.
        let Some(Operand {
            symbol,
            kind: OperandKind::Register(register),
        }) = self.operand(placeholder, layout).within(placeholder)?
        else {
            unsupported!(
                Shape::Alternation,
                "choice `{}` is not a register",
                placeholder.notation
            );
        };
        let RegisterForm::Name(width) = register.form else {
            unsupported!(
                Shape::Alternation,
                "choice `{}` is not a register name",
                placeholder.notation
            );
        };

        // Read the condition, and check it states the symbol's width: `<Wm>`'s
        // prose begins "When option<0> is set to 0, is the 32-bit name".
        let ExplanationKind::Account(account) = &self.explanation(placeholder)?.kind else {
            fail!("register `{symbol}` has no account");
        };
        let text = account.prose.text();
        let Some(prose::Description::RegisterChoice(condition)) = prose::parse(&text)? else {
            unsupported!(Shape::Prose, "{text}");
        };
        if condition.width != width.bits() {
            fail!("`{symbol}` is {}-bit by its prose", condition.width);
        }
        Ok(WidthChoice {
            symbol: choice_symbol(&symbol)?,
            class: register.class,
            field: register.field,
            width,
            condition,
        })
    }

    /// A number written by name where a table gives one, as
    /// `(<prfop>|#<imm5>)`.
    fn named_number(&self, choices: &NumberChoices, layout: &Encoding) -> Result<Operand> {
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

        // Check `<imm5>` takes every value of `Rt`, so each row's value is one.
        let Primitive::Bits(bits) = &immediate.values else {
            unsupported!(
                Shape::Alternation,
                "`{number_symbol}` takes only some values of `{}`",
                immediate.field
            );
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
        if other.field != immediate.field || other.symbol != number_symbol {
            fail!(
                "the table says to write other values of `{}` as `{}`, not `{}` as `{number_symbol}`",
                other.field,
                other.symbol,
                immediate.field
            );
        }

        // Name each number a row gives.
        let mut names = Vec::new();
        let numbers = row_values(table, &immediate.field, bits.width)?;
        for (case, number) in table.cases.iter().zip(numbers) {
            let CaseSymbol::Symbol(name) = &case.symbol else {
                unsupported!(Shape::ValueTable, "row {number}");
            };
            names.push(NumberName {
                number,
                name: normalize_text(name),
            });
        }

        // Take the named choice's symbol, `<prfop>`.
        let Notation::Symbol(symbol) = &choices.named.notation else {
            fail!("literal placeholder in a choice");
        };
        Ok(Operand {
            symbol: symbol.clone(),
            kind: OperandKind::Immediate(ImmediateOperand {
                form: ImmediateForm::Named(NumberSpelling {
                    prefix: normalize_text(choices.prefix),
                    names,
                }),
                ..immediate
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
        if is_width_specifier(placeholder) {
            return Ok(None);
        }

        // Classify from the curated link or the encoding expression.
        let Some(encodedin) = explanation.encodedin.as_ref() else {
            unsupported!(Shape::Unencoded, "not encoded in the word");
        };
        let kind = if placeholder.link == "imm__bitmask" {
            self.logical_immediate(encodedin, layout)?
        } else {
            let field = self.encoded_field(encodedin)?;
            self.kind(symbol.name(), explanation, &field, layout)?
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
        Ok(field.to_string())
    }

    fn kind(
        &self,
        symbol: &str,
        explanation: &Explanation,
        field: &str,
        layout: &Encoding,
    ) -> Result<OperandKind> {
        match &explanation.kind {
            ExplanationKind::Definition(definition) => self.enum_operand(
                symbol,
                &explanation.link,
                definition,
                free_field(layout, field)?,
            ),
            ExplanationKind::Account(account) => {
                self.account_operand(symbol, account, filled_field(layout, field)?)
            }
        }
    }

    /// The register or immediate operand an account describes.
    fn account_operand(
        &self,
        symbol: &str,
        account: &Account,
        field: &EncodingField,
    ) -> Result<OperandKind> {
        match symbol {
            "Xd" | "Xn" | "Xm" | "Xa" | "Xt" | "Xt1" | "Xt2" => {
                Ok(OperandKind::Register(RegisterOperand {
                    class: RegisterClass::Gpr,
                    field: field.name.clone(),
                    form: RegisterForm::Name(RegisterWidth::X),
                }))
            }
            "Wd" | "Wn" | "Wm" | "Wa" | "Wt" | "Wt1" | "Wt2" | "Ws" => {
                Ok(OperandKind::Register(RegisterOperand {
                    class: RegisterClass::Gpr,
                    field: field.name.clone(),
                    form: RegisterForm::Name(RegisterWidth::W),
                }))
            }
            "m" => Ok(OperandKind::Register(RegisterOperand {
                class: RegisterClass::Gpr,
                field: field.name.clone(),
                form: RegisterForm::Number,
            })),
            "Xd|SP" | "Xn|SP" | "Xm|SP" => Ok(OperandKind::Register(RegisterOperand {
                class: RegisterClass::GprSp,
                field: field.name.clone(),
                form: RegisterForm::Name(RegisterWidth::X),
            })),
            "Wd|WSP" | "Wn|WSP" => Ok(OperandKind::Register(RegisterOperand {
                class: RegisterClass::GprSp,
                field: field.name.clone(),
                form: RegisterForm::Name(RegisterWidth::W),
            })),
            "amount" | "imm" | "imm5" | "immr" | "imms" | "label" | "lsb" | "pimm" | "shift"
            | "simm" => Ok(OperandKind::Immediate(ImmediateOperand {
                values: self.immediate_values(account, field.value.width())?,
                field: field.name.clone(),
                form: ImmediateForm::Value,
            })),
            _ => unsupported!(Shape::UnknownOperand, "{}", account.prose.text()),
        }
    }

    /// An enumerable operand from its value-table definition.
    fn enum_operand(
        &self,
        symbol: &str,
        link: &str,
        definition: &Definition,
        field: &EncodingField,
    ) -> Result<OperandKind> {
        // Read the value each row gives.
        let values = row_values(definition, &field.name, field.value.width())?;

        // Check the rows list every value the operand takes.
        check_rows_complete(definition)?;

        // Make each row a variant with its value and its text.
        let mut variants = Vec::new();
        for (case, value) in definition.cases.iter().zip(values) {
            // A reserved row is not a valid IR value and has no variant.
            if let Some(spelling) = row_spelling(&case.symbol) {
                variants.push(EnumVariant {
                    ident: variant_ident(symbol, spelling)?,
                    value,
                    text: normalize_text(spelling),
                });
            }
        }

        // Name the type for the table's link.
        let Some(type_name) = enum_type_name(link) else {
            unsupported!(Shape::UnnamedValueTable, "`{link}`");
        };
        Ok(OperandKind::Enum(EnumOperand {
            type_name: type_name.to_string(),
            variants,
            field: field.name.clone(),
        }))
    }

    /// The logical (bitmask) immediate.
    ///
    /// Its encoding expression omits `N`. A variable `N` in the register
    /// diagram selects the 64-bit form.
    fn logical_immediate(&self, encodedin: &EncodedIn, layout: &Encoding) -> Result<OperandKind> {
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
    ///
    /// Without a stated range, an immediate takes every value its field holds.
    fn immediate_values(&self, account: &Account, width: u8) -> Result<Primitive> {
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
                asmtemplate::Term::Placeholder(specifier) if is_width_specifier(specifier) => {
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
                asmtemplate::Term::Placeholder(placeholder) => isaspec::Term::Placeholder(
                    self.syntax_placeholder(placeholder, operands)
                        .within(*placeholder)?,
                ),
                asmtemplate::Term::Optional(template) => isaspec::Term::Optional(Optional {
                    terms: self.syntax_terms(&template.terms, operands)?,
                }),
                asmtemplate::Term::Alternation(choices) => {
                    isaspec::Term::Placeholder(match Alternation::from_choices(choices) {
                        Some(Alternation::NamedNumber(number)) => {
                            self.syntax_named_number(&number, operands)?
                        }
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

    /// The syntax of a placeholder.
    fn syntax_placeholder(
        &self,
        placeholder: &Placeholder,
        operands: &Operands,
    ) -> Result<isaspec::Placeholder> {
        let operand = operands.named_by(placeholder)?;
        let spelling = match &operand.kind {
            OperandKind::Register(register) => {
                let RegisterForm::Name(width) = register.form else {
                    fail!("register number with no width specifier before it");
                };
                Spelling::Register(RegisterSpelling {
                    file: FileChoice::Fixed(FixedFile {
                        file: register_file_name(register.class, width),
                    }),
                })
            }
            OperandKind::Enum(enumerable) => Spelling::Table(SpellingTable {
                rows: enumerable
                    .variants
                    .iter()
                    .map(|variant| SpellingRow {
                        variant: variant.ident.clone(),
                        text: variant.text.clone(),
                    })
                    .collect(),
            }),
            OperandKind::Immediate(immediate) => match immediate.form {
                ImmediateForm::Value => Spelling::Value,
                ImmediateForm::Named(_) => fail!("named number outside an alternation"),
            },
            OperandKind::SplitImmediate(_) => Spelling::Value,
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

        // Choose its register file by the enum operand.
        let file = FileChoice::Table(self.file_table(specifier, register, operands)?);
        Ok(isaspec::Placeholder {
            symbol: operand.symbol.name().to_string(),
            field: operand.ir_name(),
            spelling: Spelling::Register(RegisterSpelling { file }),
        })
    }

    /// The register file for each variant of the enum operand a width
    /// specifier is keyed on.
    fn file_table(
        &self,
        specifier: &Placeholder,
        register: &RegisterOperand,
        operands: &Operands,
    ) -> Result<FileTable> {
        // Find the enum operand occupying the field the specifier is keyed on.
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
        let OperandKind::Enum(enumerable) = &owner.kind else {
            unsupported!(
                Shape::WidthSpecifier,
                "keyed on `{key}`, which `{}` occupies",
                owner.symbol
            );
        };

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
            let CaseSymbol::Symbol(letter) = &variant_row(table, variant)?.symbol else {
                fail!(
                    "the row matching variant `{}` has no one symbol",
                    variant.ident
                );
            };
            let width = letter
                .parse()
                .with_context(|| format!("width `{letter}` of variant `{}`", variant.ident))?;
            rows.push(FileRow {
                variant: variant.ident.clone(),
                file: register_file_name(register.class, width),
            });
        }
        Ok(FileTable {
            field: owner.ir_name(),
            rows,
        })
    }

    /// The syntax of a named number, spelled by its names and its prefix.
    fn syntax_named_number(
        &self,
        choices: &NumberChoices,
        operands: &Operands,
    ) -> Result<isaspec::Placeholder> {
        let operand = operands.named_by(choices.named)?;
        let OperandKind::Immediate(ImmediateOperand {
            form: ImmediateForm::Named(spelling),
            ..
        }) = &operand.kind
        else {
            fail!("`{}` is not a named number", operand.symbol);
        };
        Ok(isaspec::Placeholder {
            symbol: operand.symbol.name().to_string(),
            field: operand.ir_name(),
            spelling: Spelling::Number(spelling.clone()),
        })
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
            class,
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

        // Give each variant the file of the width its value selects: `Uxtw`
        // and `Sxtw` print `w3`, `Lsl` and `Sxtx` `x3`.
        let mut rows = Vec::new();
        for variant in &enumerable.variants {
            rows.push(FileRow {
                variant: variant.ident.clone(),
                file: register_file_name(*class, selection.width(variant.value)),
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

/// The field of the encoding struct that is the whole diagram field `name`.
///
/// Every bit must be `x`. `ADD_64_addsub_shift` gives `shift` as `xx`, so
/// `<shift>`, a value table, fills `shift`. A diagram field with a fixed or
/// should-be bit is unsupported, since a value table is keyed on the whole
/// field.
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
            declared_ty: None,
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
            // The field holds the value unchanged.
            Primitive::Bits(_) | Primitive::Bounded(_) => Source::Direct(ir),
            // The field holds the value divided by the stride.  Two's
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

/// The symbol of the register an alternation's choice names, less its width
/// letter: `<m>` for `<Wm>`.
fn choice_symbol(symbol: &Symbol) -> Result<Symbol> {
    let Some(name) = symbol.name().strip_prefix(['W', 'X']) else {
        fail!("choice `{symbol}` has no width letter");
    };
    Ok(Symbol::new(name)?)
}

/// Reports whether a placeholder is a width specifier.
fn is_width_specifier(placeholder: &Placeholder) -> bool {
    match &placeholder.notation {
        Notation::Symbol(symbol) => symbol.name() == "R",
        Notation::Literal(_) => false,
    }
}

/// The one row of `table` that `variant`'s value matches.
///
/// The table is keyed on one field.
fn variant_row<'t>(table: &'t Definition, variant: &EnumVariant) -> Result<&'t Case> {
    let mut matching = Vec::new();
    for case in &table.cases {
        let [pattern] = case.patterns.as_slice() else {
            unreachable!("a row has one pattern per keyed field");
        };
        if pattern.matches(variant.value) {
            matching.push(case);
        }
    }
    let [row] = matching.as_slice() else {
        fail!("{} rows match variant `{}`", matching.len(), variant.ident);
    };
    Ok(row)
}

/// The value each row of a value table gives, in row order.
///
/// The table is keyed on `field` alone, of `width` bits, and gives each value
/// once.
fn row_values(table: &Definition, field: &str, width: u8) -> Result<Vec<u32>> {
    // Check the table is keyed on the field.
    if table.fields != [field] {
        let keyed: Vec<String> = table
            .fields
            .iter()
            .map(|name| format!("`{name}`"))
            .collect();
        fail!(
            "value table is keyed on {}, not `{field}`",
            keyed.join(" and ")
        );
    }

    // Read each row's pattern as a value of the field.
    let mut values = Vec::new();
    for case in &table.cases {
        let [pattern] = case.patterns.as_slice() else {
            unreachable!("a row has one pattern per keyed field");
        };
        if !pattern.concrete() {
            unsupported!(Shape::ValueTable, "pattern `{pattern}`");
        }
        if pattern.bits.len() != usize::from(width) {
            fail!("pattern `{pattern}` is not the {width} bits of `{field}`");
        }
        if values.contains(&pattern.value()) {
            fail!("pattern `{pattern}` appears twice");
        }
        values.push(pattern.value());
    }
    Ok(values)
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
        None | Some(prose::ClosingStatement::PreferredLsl) => Ok(()),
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
        // The index amount tables differ only in their nonzero amount (`#1`,
        // `#2`, `#3`), so we name each for it.
        "amount_option__2" => "IndexAmount1",
        "amount_option__4" => "IndexAmount2",
        "amount_option__6" => "IndexAmount3",
        _ => return None,
    })
}

/// The spelling a value-table row's variant is named and printed by.
///
/// Heuristic: of several, the last. Every row with two spellings in the
/// release is `LSL|UXTW` or `LSL|UXTX`, and each has a "must be" sentence
/// naming the last.
fn row_spelling(symbol: &CaseSymbol) -> Option<&str> {
    match symbol {
        CaseSymbol::Reserved => None,
        CaseSymbol::Symbol(spelling) => Some(spelling),
        CaseSymbol::Alternatives(spellings) => {
            Some(spellings.last().expect("two or more spellings"))
        }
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
/// prefix: `#3` under `<amount>` is `Amount3`.
fn variant_ident(symbol: &str, spelling: &str) -> Result<String> {
    // Prefix a bare immediate with the symbol.
    if let Some(digits) = spelling.strip_prefix('#')
        && !digits.is_empty()
        && digits.chars().all(|c| c.is_ascii_digit())
    {
        return Ok(format!("{}{digits}", symbol.to_upper_camel_case()));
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
    }
}
