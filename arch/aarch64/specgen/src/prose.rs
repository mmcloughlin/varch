//! Parser for the MRA prose that is read as data.

use anyhow::{Context, Result, bail, ensure};
use mra::spec::Symbol;
use pest::Parser as _;
use pest::iterators::Pair;
use pest_derive::Parser;

use crate::registers::{RegisterClass, RegisterFile, SimdFpView};

#[derive(Parser)]
#[grammar = "src/prose.pest"]
struct ProseParser;

/// A recognised operand description, by prose shape. These are sentence
/// shapes, distinct from the operand types in [`crate::classify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    Immediate(Immediate),
    /// A register written by its name, in one view.
    RegisterName(RegisterFile),
    /// A register written by its number.
    RegisterNumber(RegisterClass),
    RegisterChoice(RegisterChoice),
    AmountPresence(AmountPresence),
}

/// An immediate, by the shape of the sentence stating its values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Immediate {
    ShiftAmount(ShiftAmount),
    Unsigned(UnsignedImmediate),
    ByteOffset(ByteOffset),
    ImmediateShift(ImmediateShift),
    BitPosition(BitPosition),
    Label(Label),
    PrefetchOperation(PrefetchOperation),
    FlagSpecifier(FlagSpecifier),
}

/// A shift or rotate amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftAmount {
    pub range: Range,
}

/// A plain unsigned immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnsignedImmediate {
    pub range: Range,
}

/// An immediate byte offset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ByteOffset {
    pub range: Range,
    /// The number every value is a multiple of.
    pub multiple: Option<u32>,
}

/// A left shift applied to an immediate, listed as the values it takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImmediateShift {
    pub range: Range,
    /// The number every value is a multiple of.
    pub multiple: u32,
}

/// A bit position within a register.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitPosition {
    pub range: Range,
}

/// A program label, as its offset from the instruction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Label {
    pub range: Range,
    /// The number every offset is a multiple of.
    pub multiple: u32,
}

/// A register selected by one value of a choice bit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisterChoice {
    /// The field holding the choice bit, such as `option`.
    pub field: String,
    /// The choice bit's position in the field.
    pub choice_bit: u8,
    /// The choice bit's value that selects this register.
    pub value: u8,
    /// The register it selects.
    pub register: RegisterFile,
}

/// An amount of `#0` whose presence a bit records.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AmountPresence {
    /// The field holding the bit, such as `S`.
    pub field: String,
    /// The bit's value where the amount is omitted.
    pub absent: u8,
    /// The bit's value where the amount is written.
    pub present: u8,
}

/// A prefetch operation, written as its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefetchOperation {
    pub range: Range,
}

/// A state of the condition flags, written as its number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagSpecifier {
    pub range: Range,
}

/// A value table intro the grammar recognises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TableIntro {
    /// The table chooses the view of the register number after it.
    WidthSpecifier,
    /// The table gives a vector element's size.
    ElementSize,
    /// The table gives a vector element's index, as the bits holding it.
    ElementIndex,
}

/// A recognised closing statement of a value table, by prose shape.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClosingStatement {
    /// The values the rows do not name are written as another symbol.
    OtherEncodings(OtherEncodings),
    /// `LSL` is preferred to a row's other spelling in some cases.
    PreferredLsl,
    /// `X` is permitted in place of the table's `W` in assembler source.
    WSpecifierPermitted,
}

/// The symbol a value table's other values are written as.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherEncodings {
    /// The field, such as `Rt`.
    pub field: String,
    /// The symbol, such as `<imm5>`.
    pub symbol: Symbol,
}

/// An inclusive `[min, max]` value range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: i64,
    pub max: i64,
}

impl Immediate {
    /// The range of values the sentence states.
    pub fn range(&self) -> Range {
        match self {
            Immediate::ShiftAmount(s) => s.range,
            Immediate::Unsigned(u) => u.range,
            Immediate::ByteOffset(o) => o.range,
            Immediate::ImmediateShift(s) => s.range,
            Immediate::BitPosition(p) => p.range,
            Immediate::Label(l) => l.range,
            Immediate::PrefetchOperation(o) => o.range,
            Immediate::FlagSpecifier(f) => f.range,
        }
    }

    /// The number the sentence states the values are multiples of.
    pub fn multiple(&self) -> Option<u32> {
        match self {
            Immediate::ShiftAmount(_)
            | Immediate::Unsigned(_)
            | Immediate::BitPosition(_)
            | Immediate::PrefetchOperation(_)
            | Immediate::FlagSpecifier(_) => None,
            Immediate::ByteOffset(o) => o.multiple,
            Immediate::ImmediateShift(s) => Some(s.multiple),
            Immediate::Label(l) => Some(l.multiple),
        }
    }
}

/// Parse an operand-account description.
///
/// Returns `None` for prose the grammar does not recognise.
pub fn parse(prose: &str) -> Result<Option<Description>> {
    let description = match ProseParser::parse(Rule::description, prose) {
        Ok(mut pairs) => pairs.next().expect("description yields one pair"),
        Err(_) => return Ok(None),
    };
    let category = description
        .into_inner()
        .next()
        .expect("description has a category");
    let description =
        category_description(&category).with_context(|| format!("operand prose {prose:?}"))?;
    Ok(Some(description))
}

/// The description a category pair states.
fn category_description(category: &Pair<'_, Rule>) -> Result<Description> {
    Ok(match category.as_rule() {
        Rule::register_name => Description::RegisterName(register_name(category)?),
        Rule::register_number => Description::RegisterNumber(register_class(category)),
        Rule::register_choice => Description::RegisterChoice(register_choice(category)?),
        Rule::amount_presence => Description::AmountPresence(amount_presence(category)?),
        // A label states its range by its reach, with no word for its sign.
        Rule::label => Description::Immediate(Immediate::Label(label(category)?)),
        Rule::shift_amount => Description::Immediate(Immediate::ShiftAmount(ShiftAmount {
            range: signed_range(category)?,
        })),
        Rule::imm => {
            let range = signed_range(category)?;
            check_width(category, range)?;
            Description::Immediate(Immediate::Unsigned(UnsignedImmediate { range }))
        }
        Rule::byte_offset => Description::Immediate(Immediate::ByteOffset(ByteOffset {
            range: signed_range(category)?,
            multiple: offset_multiple(category.clone())?,
        })),
        Rule::immediate_shift => {
            Description::Immediate(Immediate::ImmediateShift(ImmediateShift {
                range: signed_range(category)?,
                multiple: shift_multiple(category.clone())?,
            }))
        }
        Rule::bit_position => Description::Immediate(Immediate::BitPosition(BitPosition {
            range: signed_range(category)?,
        })),
        Rule::prefetch_operation => {
            Description::Immediate(Immediate::PrefetchOperation(PrefetchOperation {
                range: signed_range(category)?,
            }))
        }
        Rule::flag_specifier => Description::Immediate(Immediate::FlagSpecifier(FlagSpecifier {
            range: signed_range(category)?,
        })),
        other => unreachable!("unexpected category rule: {other:?}"),
    })
}

/// The range a category pair states, checked against its word for its sign.
///
/// The sentence says "signed" exactly when the minimum is negative.
fn signed_range(category: &Pair<'_, Rule>) -> Result<Range> {
    let range = category_range(category.clone())?;
    let signed = inner(category, Rule::signed).is_some();
    ensure!(
        signed == (range.min < 0),
        "its word disagrees with a range from {}",
        range.min
    );
    Ok(range)
}

/// Parse a value table's intro.
///
/// Returns `None` for prose the grammar does not recognise.
pub fn parse_table_intro(prose: &str) -> Option<TableIntro> {
    let pairs = ProseParser::parse(Rule::table_intro, prose).ok()?;
    for pair in pairs.flatten() {
        return Some(match pair.as_rule() {
            Rule::width_specifier => TableIntro::WidthSpecifier,
            Rule::element_size => TableIntro::ElementSize,
            Rule::element_index => TableIntro::ElementIndex,
            // The intro itself.
            _ => continue,
        });
    }
    None
}

/// Parse a value table's closing statement.
///
/// Returns `None` for prose the grammar does not recognise.
pub fn parse_closing_statement(prose: &str) -> Result<Option<ClosingStatement>> {
    let Ok(pairs) = ProseParser::parse(Rule::closing_statement, prose) else {
        return Ok(None);
    };
    for pair in pairs.flatten() {
        return Ok(Some(match pair.as_rule() {
            Rule::other_encodings => ClosingStatement::OtherEncodings(OtherEncodings {
                field: inner_text(&pair, Rule::field_name)?.to_string(),
                symbol: inner_text(&pair, Rule::symbol)?.parse()?,
            }),
            Rule::preferred_lsl => ClosingStatement::PreferredLsl,
            Rule::w_specifier_permitted => ClosingStatement::WSpecifierPermitted,
            // The statement itself, and the rules within it.
            _ => continue,
        }));
    }
    bail!("unknown closing statement {prose:?}");
}

/// The range and multiple a label states.
///
/// The sentence states how far the label reaches either side of the
/// instruction, so the range runs from `-reach` to the last multiple below
/// `reach`: +/-1MB times 4 is -1048576 to 1048572. A label stating no
/// multiple is a multiple of 1, and a page label one of 4096.
fn label(category: &Pair<'_, Rule>) -> Result<Label> {
    // Read the reach and the multiple.
    let reach = bytes(inner(category, Rule::reach).context("label states no reach")?)?;
    let multiple = match inner(category, Rule::multiple) {
        Some(multiple) => multiple.as_str().parse()?,
        None => 1,
    };

    // Check a page label is a multiple of the page.
    let page = inner(category, Rule::page).is_some();
    ensure!(
        !page || multiple == 4096,
        "a page label is a multiple of 4096, not {multiple}"
    );
    Ok(Label {
        range: Range {
            min: -reach,
            max: reach - i64::from(multiple),
        },
        multiple,
    })
}

/// The class of the register a name or number pair states.
///
/// A SIMD&FP register, or a general-purpose one with the stack pointer at 31
/// where stated and the zero register otherwise.
fn register_class(pair: &Pair<'_, Rule>) -> RegisterClass {
    if inner(pair, Rule::simd_fp).is_some() {
        RegisterClass::SimdFp
    } else if inner(pair, Rule::stack_pointer).is_some() {
        RegisterClass::GprSp
    } else {
        RegisterClass::Gpr
    }
}

/// The register a name pair states.
fn register_name(pair: &Pair<'_, Rule>) -> Result<RegisterFile> {
    let class = register_class(pair);

    // A SIMD&FP register stating no width is written as a vector: `v2`.
    let Some(width) = inner(pair, Rule::width) else {
        return Ok(RegisterFile::SimdFp(SimdFpView::V));
    };
    class.file_of_width(width.as_str().parse()?)
}

/// The register choice a category pair states.
fn register_choice(category: &Pair<'_, Rule>) -> Result<RegisterChoice> {
    let name =
        inner(category, Rule::register_name).context("register choice states no register")?;
    Ok(RegisterChoice {
        field: inner_text(category, Rule::field_name)?.to_string(),
        choice_bit: inner_text(category, Rule::bit_index)?.parse()?,
        value: inner_text(category, Rule::bit_value)?.parse()?,
        register: register_name(&name)?,
    })
}

/// The presence of an amount a category pair states.
fn amount_presence(category: &Pair<'_, Rule>) -> Result<AmountPresence> {
    let presence = AmountPresence {
        field: inner_text(category, Rule::field_name)?.to_string(),
        absent: inner_text(category, Rule::absent_value)?.parse()?,
        present: inner_text(category, Rule::present_value)?.parse()?,
    };
    ensure!(
        presence.absent != presence.present,
        "the amount is encoded as {} both where it is omitted and where it is written",
        presence.absent,
    );
    Ok(presence)
}

/// The bytes a reach states, in binary units: 1MB is 2^20 and 1GB 2^30.
fn bytes(reach: Pair<'_, Rule>) -> Result<i64> {
    let mut parts = reach.into_inner();
    let count: i64 = parts
        .next()
        .context("reach states no count")?
        .as_str()
        .parse()?;
    let shift = match parts.next().context("reach states no unit")?.as_str() {
        "KB" => 10,
        "MB" => 20,
        "GB" => 30,
        unit => bail!("unexpected unit {unit}"),
    };
    Ok(count << shift)
}

/// The width a word states: "five" is 5.
fn word_width(word: &str) -> Result<u32> {
    Ok(match word {
        "five" => 5,
        _ => bail!("unexpected width {word}"),
    })
}

/// The multiple a byte offset states.
///
/// A scaled offset states it twice, as `a multiple of N` and as
/// `<pimm>/N` or `<imm>/N`.
fn offset_multiple(category: Pair<'_, Rule>) -> Result<Option<u32>> {
    let stated: Vec<u32> = category
        .into_inner()
        .filter(|pair| matches!(pair.as_rule(), Rule::multiple | Rule::divisor))
        .map(|pair| pair.as_str().parse())
        .collect::<Result<_, _>>()?;
    match stated.as_slice() {
        [] => Ok(None),
        [multiple, divisor] if multiple == divisor => Ok(Some(*multiple)),
        _ => bail!("expected an equal multiple and divisor, found {stated:?}"),
    }
}

/// The multiple an immediate shift states.
///
/// The sentence lists the values and the divisor they are encoded by, as
/// `MOVK_64_movewide` does: `either 0 (the default), 16, 32, or 48, encoded
/// in the "hw" field as <shift>/16`. The values are checked to be the
/// multiples of the divisor from zero.
fn shift_multiple(category: Pair<'_, Rule>) -> Result<u32> {
    // Read the divisor and the values.
    let divisor: u32 = inner_text(&category, Rule::divisor)?.parse()?;
    let values: Vec<i64> = category
        .into_inner()
        .filter(|pair| pair.as_rule() == Rule::shift_values)
        .flat_map(Pair::into_inner)
        .map(|value| value.as_str().parse())
        .collect::<Result<_, _>>()?;

    // Check the values are 0, N, 2N and so on.
    let mut expected = 0;
    for value in &values {
        ensure!(
            *value == expected,
            "expected the multiples of {divisor} from zero, found {values:?}",
        );
        expected += i64::from(divisor);
    }
    Ok(divisor)
}

/// Check the width an immediate states, if any, against its range.
fn check_width(category: &Pair<'_, Rule>, range: Range) -> Result<()> {
    let Some(width) = inner(category, Rule::width) else {
        return Ok(());
    };
    let width: u32 = width.as_str().parse()?;
    let max = 1i64
        .checked_shl(width)
        .and_then(|bound| bound.checked_sub(1));
    ensure!(
        range.min == 0 && Some(range.max) == max,
        "its width of {width} bits disagrees with the range {} to {}",
        range.min,
        range.max,
    );
    Ok(())
}

/// The range a category pair states.
///
/// An immediate shift states it as the first and last of its values, and an
/// immediate stated by its width as every value the width holds.
fn category_range(category: Pair<'_, Rule>) -> Result<Range> {
    // Read a width stated in words.
    if let Some(word) = inner(&category, Rule::width_word) {
        let width = word_width(word.as_str())?;
        return Ok(Range {
            min: 0,
            max: (1 << width) - 1,
        });
    }

    // Read the stated range.
    let range = category
        .into_inner()
        .find(|p| matches!(p.as_rule(), Rule::range | Rule::shift_values))
        .expect("category has a range");
    let mut bounds = range.into_inner();
    let min = bounds.next().expect("range has a min").as_str().parse()?;
    let max = bounds
        .next_back()
        .expect("range has a max")
        .as_str()
        .parse()?;
    Ok(Range { min, max })
}

/// The first pair of `rule` anywhere within `pair`.
fn inner<'i>(pair: &Pair<'i, Rule>, rule: Rule) -> Option<Pair<'i, Rule>> {
    pair.clone()
        .into_inner()
        .flatten()
        .find(|candidate| candidate.as_rule() == rule)
}

/// The text of the first pair of `rule` anywhere within `pair`.
fn inner_text<'i>(pair: &Pair<'i, Rule>, rule: Rule) -> Result<&'i str> {
    let found = inner(pair, rule).with_context(|| format!("no {rule:?} in {:?}", pair.as_str()))?;
    Ok(found.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registers::GprWidth;

    /// The label a sentence states.
    fn parse_label(prose: &str) -> Label {
        match parse(prose).unwrap() {
            Some(Description::Immediate(Immediate::Label(label))) => label,
            other => panic!("expected a label, found {other:?}"),
        }
    }

    /// The register a sentence states.
    fn parse_register_name(prose: &str) -> RegisterFile {
        match parse(prose).unwrap() {
            Some(Description::RegisterName(file)) => file,
            other => panic!("expected a register name, found {other:?}"),
        }
    }

    /// A prefetch operation's number is read only with the sentence limiting
    /// it to values with no name.
    #[test]
    fn test_prefetch_operation() {
        // `PRFM_P_ldst_pos`.
        assert_eq!(
            parse(
                r#"Is the prefetch operation encoding as an immediate, in the range 0 to 31, encoded in the "Rt" field. This syntax is only for encodings that are not accessible using <prfop>."#
            )
            .unwrap(),
            Some(Description::Immediate(Immediate::PrefetchOperation(
                PrefetchOperation {
                    range: Range { min: 0, max: 31 },
                }
            )))
        );

        // `PRFM_P_ldst_pos`, its first sentence.
        assert_eq!(
            parse(
                r#"Is the prefetch operation encoding as an immediate, in the range 0 to 31, encoded in the "Rt" field."#
            )
            .unwrap(),
            None
        );
    }

    /// An immediate stated by its width takes every value of that width.
    #[test]
    fn test_immediate_width() {
        // `CCMP_64_condcmp_imm`.
        assert_eq!(
            parse(r#"Is a five bit unsigned (positive) immediate encoded in the "imm5" field."#)
                .unwrap(),
            Some(Description::Immediate(Immediate::Unsigned(
                UnsignedImmediate {
                    range: Range { min: 0, max: 31 },
                }
            )))
        );
    }

    /// A byte offset is read whether or not it is optional.
    #[test]
    fn test_byte_offset() {
        // `LDUR_64_ldst_unscaled`, an optional offset.
        assert_eq!(
            parse(
                r#"Is the optional signed immediate byte offset, in the range -256 to 255, defaulting to 0 and encoded in the "imm9" field."#
            )
            .unwrap(),
            Some(Description::Immediate(Immediate::ByteOffset(ByteOffset {
                range: Range { min: -256, max: 255 },
                multiple: None,
            })))
        );

        // `LDR_64_ldst_immpre`, a required offset.
        assert_eq!(
            parse(
                r#"Is the signed immediate byte offset, in the range -256 to 255, encoded in the "imm9" field."#
            )
            .unwrap(),
            Some(Description::Immediate(Immediate::ByteOffset(ByteOffset {
                range: Range { min: -256, max: 255 },
                multiple: None,
            })))
        );

        // `LDP_64_ldstpair_pre`, stated for two variants.
        assert_eq!(
            parse(
                r#"For the "Post-index 64-bit" and "Pre-index 64-bit" variants: is the signed immediate byte offset, a multiple of 8 in the range -512 to 504, encoded in the "imm7" field as <imm>/8."#
            )
            .unwrap(),
            Some(Description::Immediate(Immediate::ByteOffset(ByteOffset {
                range: Range {
                    min: -512,
                    max: 504
                },
                multiple: Some(8),
            })))
        );
    }

    /// The flag specifier is read as a category of its own.
    #[test]
    fn test_flag_specifier() {
        // `CCMP_64_condcmp_imm`.
        assert_eq!(
            parse(
                r#"Is the flag bit specifier, an immediate in the range 0 to 15, giving the alternative state for the 4-bit NZCV condition flags, encoded in the "nzcv" field."#
            )
            .unwrap(),
            Some(Description::Immediate(Immediate::FlagSpecifier(FlagSpecifier {
                range: Range { min: 0, max: 15 },
            })))
        );
    }

    /// Each intro shape is recognised and an unknown one is not.
    #[test]
    fn test_table_intro() {
        // `ADD_64_addsub_ext`.
        assert_eq!(
            parse_table_intro("Is a width specifier, "),
            Some(TableIntro::WidthSpecifier)
        );

        // `ADDV_asimdall_only`.
        assert_eq!(
            parse_table_intro("Is the destination width specifier, "),
            Some(TableIntro::WidthSpecifier)
        );

        // `SQDMLAL_asisddiff_only`.
        assert_eq!(
            parse_table_intro("Is the source width specifier, "),
            Some(TableIntro::WidthSpecifier)
        );

        // `DUP_asimdins_DR_r`.
        assert_eq!(
            parse_table_intro("Is the width specifier for the general-purpose source register, "),
            Some(TableIntro::WidthSpecifier)
        );

        // `UMOV_asimdins_W_w`'s `<Ts>`.
        assert_eq!(
            parse_table_intro("Is an element size specifier, "),
            Some(TableIntro::ElementSize)
        );

        // `UMOV_asimdins_W_w`'s `<index>`.
        assert_eq!(
            parse_table_intro(r#"For the "32-bit" variant: is the element index"#),
            Some(TableIntro::ElementIndex)
        );

        // `ADDV_asimdall_only`'s `<T>`.
        assert_eq!(parse_table_intro("Is an arrangement specifier, "), None);

        // `MOV_DUP_asisdone_only`'s `<T>` stands before no register.
        assert_eq!(parse_table_intro("Is the element width specifier, "), None);
    }

    /// Each closing statement is read by its shape, and an unknown one is not.
    #[test]
    fn test_closing_statement() {
        // `PRFM_P_ldst_pos`.
        assert_eq!(
            parse_closing_statement(r#"For other encodings of the "Rt" field, use <imm5>."#)
                .unwrap(),
            Some(ClosingStatement::OtherEncodings(OtherEncodings {
                field: "Rt".to_string(),
                symbol: Symbol::new("imm5").unwrap(),
            }))
        );

        // `ADD_32_addsub_ext`.
        assert_eq!(
            parse_closing_statement(
                r#"If "Rd" or "Rn" is '11111' (WSP) and "option" is '010' then LSL is preferred, but may be omitted when "imm3" is '000'. In all other cases <extend> is required and must be UXTW when "option" is '010'."#
            )
            .unwrap(),
            Some(ClosingStatement::PreferredLsl)
        );

        // `ADDS_64S_addsub_ext`.
        assert_eq!(
            parse_closing_statement(
                r#"If "Rn" is '11111' (SP) and "option" is '011' then LSL is preferred, but may be omitted when "imm3" is '000'. In all other cases <extend> is required and must be UXTX when "option" is '011'."#
            )
            .unwrap(),
            Some(ClosingStatement::PreferredLsl)
        );

        // `TBZ_only_testbranch`.
        assert_eq!(
            parse_closing_statement(
                r"In assembler source code an 'X' specifier is always permitted, but a 'W' specifier is only permitted when the bit number is less than 32."
            )
            .unwrap(),
            Some(ClosingStatement::WSpecifierPermitted)
        );

        // `DMB_BO_barriers`, its first sentence.
        assert_eq!(
            parse_closing_statement(
                r#"All encodings of "CRm" that are listed as reserved can be encoded using the #<imm> syntax."#
            )
            .unwrap(),
            None
        );
    }

    /// A general-purpose register has the stack pointer at 31 where stated,
    /// and the zero register otherwise; a SIMD&FP register is read in each of
    /// its views.
    ///
    /// The words naming its role are free, so a sentence stating more about
    /// the file must go unread rather than be read as a plain register.
    #[test]
    fn test_register_name() {
        // `ADD_32_addsub_shift`, the zero register.
        assert_eq!(
            parse_register_name(
                r#"Is the 32-bit name of the first general-purpose source register, encoded in the "Rn" field."#
            ),
            RegisterFile::Gpr(GprWidth::W)
        );

        // `LDR_64_ldst_pos`, the stack pointer.
        assert_eq!(
            parse_register_name(
                r#"Is the 64-bit name of the general-purpose base register or stack pointer, encoded in the "Rn" field."#
            ),
            RegisterFile::GprSp(GprWidth::X)
        );

        // `MADD_64A_dp_3src`, a role after the register.
        assert_eq!(
            parse_register_name(
                r#"Is the 64-bit name of the third general-purpose source register holding the addend, encoded in the "Ra" field."#
            ),
            RegisterFile::Gpr(GprWidth::X)
        );

        // `STXR_SR32_ldstexclr`, closed by the values written.
        assert_eq!(
            parse_register_name(
                r#"Is the 32-bit name of the general-purpose register into which the status result of the store exclusive is written, encoded in the "Rs" field. The value returned is: 0: If the operation updates memory. 1: If the operation fails to update memory."#
            ),
            RegisterFile::Gpr(GprWidth::W)
        );

        // `RET_64R_branch_reg`, closed by its default.
        assert_eq!(
            parse_register_name(
                r#"Is the 64-bit name of the general-purpose register holding the address to be branched to, encoded in the "Rn" field. Defaults to X30 if absent."#
            ),
            RegisterFile::Gpr(GprWidth::X)
        );

        // `LDR_B_ldst_regoff` to `LDR_Q_ldst_regoff`, a SIMD&FP register in
        // each view.
        for (bits, view) in [
            (8, SimdFpView::B),
            (16, SimdFpView::H),
            (32, SimdFpView::S),
            (64, SimdFpView::D),
            (128, SimdFpView::Q),
        ] {
            assert_eq!(
                parse_register_name(&format!(
                    r#"Is the {bits}-bit name of the SIMD&FP register to be transferred, encoded in the "Rt" field."#
                )),
                RegisterFile::SimdFp(view)
            );
        }

        // `STP_D_ldstpair_pre`, a role on both sides of the SIMD&FP register.
        assert_eq!(
            parse_register_name(
                r#"Is the 64-bit name of the first SIMD&FP register to be transferred, encoded in the "Rt" field."#
            ),
            RegisterFile::SimdFp(SimdFpView::D)
        );

        // `CNT_asimdmisc_R`, a SIMD&FP register written with its arrangement.
        assert_eq!(
            parse_register_name(
                r#"Is the name of the SIMD&FP destination register, encoded in the "Rd" field."#
            ),
            RegisterFile::SimdFp(SimdFpView::V)
        );

        // `CASP_CP64_comswappr`, which must be even.
        assert_eq!(
            parse(
                r#"Is the 64-bit name of the first general-purpose register to be compared and loaded, encoded in the "Rs" field. <Xs> must be an even-numbered register."#
            )
            .unwrap(),
            None
        );

        // `LD1_asisdlsep_R1_r1`, which excludes the zero register.
        assert_eq!(
            parse(
                r#"Is the 64-bit name of the general-purpose post-index register, excluding XZR, encoded in the "Rm" field."#
            )
            .unwrap(),
            None
        );
    }

    /// A register written by its number is read with its role before or
    /// after the register.
    #[test]
    fn test_register_number() {
        // `ADD_64_addsub_ext`.
        assert_eq!(
            parse(
                r#"Is the number [0-30] of the second general-purpose source register or the name ZR (31), encoded in the "Rm" field."#
            )
            .unwrap(),
            Some(Description::RegisterNumber(RegisterClass::Gpr))
        );

        // `TBZ_only_testbranch`, a role after the register.
        assert_eq!(
            parse(
                r#"Is the number [0-30] of the general-purpose register to be tested or the name ZR (31), encoded in the "Rt" field."#
            )
            .unwrap(),
            Some(Description::RegisterNumber(RegisterClass::Gpr))
        );

        // `ADDV_asimdall_only`.
        assert_eq!(
            parse(
                r#"Is the number of the SIMD&FP destination register, encoded in the "Rd" field."#
            )
            .unwrap(),
            Some(Description::RegisterNumber(RegisterClass::SimdFp))
        );
    }

    /// Each register choice states the field bit selecting it and the
    /// register it selects.
    #[test]
    fn test_register_choice() {
        // `LDR_64_ldst_regoff`, the 32-bit choice.
        assert_eq!(
            parse(
                r#"When option<0> is set to 0, is the 32-bit name of the general-purpose index register, encoded in the "Rm" field."#
            )
            .unwrap(),
            Some(Description::RegisterChoice(RegisterChoice {
                field: "option".to_string(),
                choice_bit: 0,
                value: 0,
                register: RegisterFile::Gpr(GprWidth::W),
            }))
        );

        // `LDR_64_ldst_regoff`, the 64-bit choice.
        assert_eq!(
            parse(
                r#"When option<0> is set to 1, is the 64-bit name of the general-purpose index register, encoded in the "Rm" field."#
            )
            .unwrap(),
            Some(Description::RegisterChoice(RegisterChoice {
                field: "option".to_string(),
                choice_bit: 0,
                value: 1,
                register: RegisterFile::Gpr(GprWidth::X),
            }))
        );
    }

    /// An amount's presence is read with the field and the value for each
    /// spelling.
    #[test]
    fn test_amount_presence() {
        let presence = Some(Description::AmountPresence(AmountPresence {
            field: "S".to_string(),
            absent: 0,
            present: 1,
        }));

        // `LDRB_32BL_ldst_regoff`.
        assert_eq!(
            parse(
                r#"Is the index shift amount, it must be #0, encoded in "S" as 0 if omitted, or as 1 if present."#
            )
            .unwrap(),
            presence
        );

        // `LDR_BL_ldst_regoff`, stated for two variants.
        assert_eq!(
            parse(
                r#"For the "8-bit with extended register offset" and "8-bit with shifted register offset" variants: is the index shift amount, it must be #0, encoded in "S" as 0 if omitted, or as 1 if present."#
            )
            .unwrap(),
            presence
        );
    }

    /// Each label sentence runs from minus its reach to the last multiple
    /// below it.
    #[test]
    fn test_label() {
        // `B_only_branch_imm`.
        assert_eq!(
            parse_label(
                r#"Is the program label to be unconditionally branched to. Its offset from the address of this instruction, in the range +/-128MB, is encoded as "imm26" times 4."#
            ),
            Label {
                range: Range {
                    min: -134217728,
                    max: 134217724
                },
                multiple: 4,
            }
        );

        // `B_only_condbranch`.
        assert_eq!(
            parse_label(
                r#"Is the program label to be conditionally branched to. Its offset from the address of this instruction, in the range +/-1MB, is encoded as "imm19" times 4."#
            ),
            Label {
                range: Range {
                    min: -1048576,
                    max: 1048572
                },
                multiple: 4,
            }
        );

        // `LDR_32_loadlit`.
        assert_eq!(
            parse_label(
                r#"Is the program label from which the data is to be loaded. Its offset from the address of this instruction, in the range +/-1MB, is encoded as "imm19" times 4."#
            ),
            Label {
                range: Range {
                    min: -1048576,
                    max: 1048572
                },
                multiple: 4,
            }
        );

        // `TBZ_only_testbranch`, the one stated in kilobytes.
        assert_eq!(
            parse_label(
                r#"Is the program label to be conditionally branched to. Its offset from the address of this instruction, in the range +/-32KB, is encoded as "imm14" times 4."#
            ),
            Label {
                range: Range {
                    min: -32768,
                    max: 32764
                },
                multiple: 4,
            }
        );

        // `ADR_only_pcreladdr`, which states no multiple.
        assert_eq!(
            parse_label(
                r#"Is the program label whose address is to be calculated. Its offset from the address of this instruction, in the range +/-1MB, is encoded in "immhi:immlo"."#
            ),
            Label {
                range: Range {
                    min: -1048576,
                    max: 1048575
                },
                multiple: 1,
            }
        );

        // `ADRP_only_pcreladdr`, a page offset stated in gigabytes.
        assert_eq!(
            parse_label(
                r#"Is the program label whose 4KB page address is to be calculated. Its offset from the page address of this instruction, in the range +/-4GB, is encoded as "immhi:immlo" times 4096."#
            ),
            Label {
                range: Range {
                    min: -4294967296,
                    max: 4294963200
                },
                multiple: 4096,
            }
        );
    }
}
