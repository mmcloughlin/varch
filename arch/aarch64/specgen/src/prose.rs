//! Parser for operand-account prose.

use anyhow::{Context, Result, bail, ensure};
use pest::Parser as _;
use pest::iterators::Pair;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "src/prose.pest"]
struct ProseParser;

/// A recognised operand description, by prose shape. These are sentence
/// shapes, distinct from the operand types in [`crate::classify`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    ShiftAmount(ShiftAmount),
    Immediate(Immediate),
    ByteOffset(ByteOffset),
    ImmediateShift(ImmediateShift),
    BitPosition(BitPosition),
}

/// A shift or rotate amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShiftAmount {
    pub range: Range,
}

/// A plain unsigned immediate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Immediate {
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

/// An inclusive `[min, max]` value range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: i64,
    pub max: i64,
}

impl Description {
    /// The range of values the sentence states.
    pub fn range(&self) -> Option<Range> {
        match self {
            Description::ShiftAmount(s) => Some(s.range),
            Description::Immediate(i) => Some(i.range),
            Description::ByteOffset(o) => Some(o.range),
            Description::ImmediateShift(s) => Some(s.range),
            Description::BitPosition(p) => Some(p.range),
        }
    }

    /// The number the sentence states the values are multiples of.
    pub fn multiple(&self) -> Option<u32> {
        match self {
            Description::ShiftAmount(_)
            | Description::Immediate(_)
            | Description::BitPosition(_) => None,
            Description::ByteOffset(o) => o.multiple,
            Description::ImmediateShift(s) => Some(s.multiple),
        }
    }
}

/// Parse an operand-account description.
///
/// Returns `None` for prose the grammar does not recognise.
pub fn parse(prose: &str) -> Result<Option<Description>> {
    let lowered = prose.to_lowercase();
    let description = match ProseParser::parse(Rule::description, &lowered) {
        Ok(mut pairs) => pairs.next().expect("description yields one pair"),
        Err(_) => return Ok(None),
    };
    let category = description
        .into_inner()
        .next()
        .expect("description has a category");
    let range = category_range(category.clone())?;

    // Check the sentence says "signed" exactly when the minimum is negative.
    let signed = category
        .clone()
        .into_inner()
        .any(|pair| pair.as_rule() == Rule::signed);
    ensure!(
        signed == (range.min < 0),
        "operand prose {prose:?}: its word disagrees with a range from {}",
        range.min
    );

    Ok(Some(match category.as_rule() {
        Rule::shift_amount => Description::ShiftAmount(ShiftAmount { range }),
        Rule::imm => {
            check_width(category, range).with_context(|| format!("operand prose {prose:?}"))?;
            Description::Immediate(Immediate { range })
        }
        Rule::byte_offset => Description::ByteOffset(ByteOffset {
            range,
            multiple: offset_multiple(category)
                .with_context(|| format!("operand prose {prose:?}"))?,
        }),
        Rule::immediate_shift => Description::ImmediateShift(ImmediateShift {
            range,
            multiple: shift_multiple(category)
                .with_context(|| format!("operand prose {prose:?}"))?,
        }),
        Rule::bit_position => Description::BitPosition(BitPosition { range }),
        other => unreachable!("unexpected category rule: {other:?}"),
    }))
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
    let divisor: u32 = category
        .clone()
        .into_inner()
        .find(|pair| pair.as_rule() == Rule::divisor)
        .context("immediate shift states no divisor")?
        .as_str()
        .parse()?;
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
fn check_width(category: Pair<'_, Rule>, range: Range) -> Result<()> {
    let Some(width) = category
        .into_inner()
        .find(|pair| pair.as_rule() == Rule::width)
    else {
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
/// An immediate shift states it as the first and last of its values.
fn category_range(category: Pair<'_, Rule>) -> Result<Range> {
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
