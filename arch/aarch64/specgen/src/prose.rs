//! Parser for operand-account prose.

use anyhow::{Context, Result};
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

/// An inclusive `[min, max]` value range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Range {
    pub min: u32,
    pub max: u32,
}

impl Description {
    /// The value range, for any shape that states one.
    pub fn range(&self) -> Option<Range> {
        match self {
            Description::ShiftAmount(s) => Some(s.range),
            Description::Immediate(i) => Some(i.range),
        }
    }
}

/// Parse an operand-account description. Bails on prose the grammar does
/// not recognise, surfacing forms it must grow to cover.
pub fn parse(prose: &str) -> Result<Description> {
    let lowered = prose.to_lowercase();
    let description = ProseParser::parse(Rule::description, &lowered)
        .with_context(|| format!("unrecognised operand prose: {prose:?}"))?
        .next()
        .expect("description yields one pair");
    let category = description
        .into_inner()
        .next()
        .expect("description has a category");
    let rule = category.as_rule();
    let range = category_range(category)?;
    match rule {
        Rule::shift_amount => Ok(Description::ShiftAmount(ShiftAmount { range })),
        Rule::imm => Ok(Description::Immediate(Immediate { range })),
        other => unreachable!("unexpected category rule: {other:?}"),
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
