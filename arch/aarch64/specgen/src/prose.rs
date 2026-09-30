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
        }
    }

    /// The number the sentence states the values are multiples of.
    pub fn multiple(&self) -> Option<u32> {
        match self {
            Description::ShiftAmount(_) | Description::Immediate(_) => None,
            Description::ByteOffset(o) => o.multiple,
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
        Rule::imm => Description::Immediate(Immediate { range }),
        Rule::byte_offset => Description::ByteOffset(ByteOffset {
            range,
            multiple: offset_multiple(category)
                .with_context(|| format!("operand prose {prose:?}"))?,
        }),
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

/// The `range` of a category pair, parsed from its `min` and `max`.
fn category_range(category: Pair<'_, Rule>) -> Result<Range> {
    let range = category
        .into_inner()
        .find(|p| p.as_rule() == Rule::range)
        .expect("category has a range");
    let mut bounds = range.into_inner();
    let min = bounds.next().expect("range has a min").as_str().parse()?;
    let max = bounds.next().expect("range has a max").as_str().parse()?;
    Ok(Range { min, max })
}
