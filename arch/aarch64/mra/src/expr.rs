//! Expressions in the MRA's notation for fields and values.
//!
//! The MRA writes a field, or a value computed from fields, in a subset of
//! ASL: an `encodedin` attribute as `(imms :: immr)`, a value-table cell as
//! `UInt(imm5[4:1])`.

use std::fmt;
use std::slice;
use std::str::FromStr;

use anyhow::{Context, Result, bail};
use pest::Parser as _;
use pest::iterators::Pair;
use pest_derive::Parser;

#[derive(Parser)]
#[grammar = "src/expr.pest"]
struct ExprParser;

/// An expression in the MRA's notation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    /// One part.
    Part(Part),
    /// Two or more parts from most significant to least.
    Concat(Vec<Part>),
    /// A function applied to one argument: `UInt(imm5[4:1])`.
    Call(Call),
}

/// A function applied to one argument.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    /// The function, such as `UInt`.
    pub function: String,
    pub argument: Box<Expr>,
}

impl Expr {
    /// The fields the expression names, most significant first, where it
    /// names only whole fields.
    pub fn fields(&self) -> Option<Vec<&str>> {
        let parts = match self {
            Expr::Part(part) => slice::from_ref(part),
            Expr::Concat(parts) => parts.as_slice(),
            Expr::Call(_) => return None,
        };
        let mut fields = Vec::new();
        for part in parts {
            fields.push(part.as_ident()?);
        }
        Some(fields)
    }
}

/// A part of an expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    /// Single field name.
    Ident(String),
    /// Bit slice from a named field.
    Slice(Slice),
}

impl Part {
    /// The field the part names, if it names it whole.
    pub fn as_ident(&self) -> Option<&str> {
        match self {
            Part::Ident(name) => Some(name),
            Part::Slice(_) => None,
        }
    }
}

/// A slice into a named field's bits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slice {
    pub name: String,
    pub bits: SliceBits,
}

/// Single bit vs range slice, distinguished at the type level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SliceBits {
    /// Single-bit slice `name[bit]`.
    Bit(u8),
    /// Range slice `name[hi:lo]` with `hi > lo`.
    Range { hi: u8, lo: u8 },
}

impl SliceBits {
    /// Construct a slice from `[hi:lo]` raw values. Accepts
    /// `hi >= lo`; `hi == lo` collapses to `Bit(hi)`, so a returned
    /// `Range` always has `hi > lo`.
    pub fn range(hi: u8, lo: u8) -> Result<Self> {
        match hi.cmp(&lo) {
            std::cmp::Ordering::Less => bail!("slice range: hi {hi} < lo {lo}"),
            std::cmp::Ordering::Equal => Ok(SliceBits::Bit(hi)),
            std::cmp::Ordering::Greater => Ok(SliceBits::Range { hi, lo }),
        }
    }
}

impl fmt::Display for SliceBits {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SliceBits::Bit(bit) => write!(f, "{bit}"),
            SliceBits::Range { hi, lo } => write!(f, "{hi}:{lo}"),
        }
    }
}

impl fmt::Display for Slice {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}[{}]", self.name, self.bits)
    }
}

impl fmt::Display for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Ident(name) => f.write_str(name),
            Part::Slice(slice) => slice.fmt(f),
        }
    }
}

impl fmt::Display for Call {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}({})", self.function, self.argument)
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Expr::Part(part) => part.fmt(f),
            Expr::Call(call) => call.fmt(f),
            Expr::Concat(parts) => {
                f.write_str("(")?;
                for (i, part) in parts.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" :: ")?;
                    }
                    part.fmt(f)?;
                }
                f.write_str(")")
            }
        }
    }
}

impl FromStr for Expr {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let mut pairs = ExprParser::parse(Rule::text, s)?;
        let top = pairs.next().expect("text always yields one pair");
        let expr = top
            .into_inner()
            .find(|p| p.as_rule() == Rule::expr)
            .expect("text has an expr child");
        build_expr(expr)
    }
}

fn build_expr(pair: Pair<'_, Rule>) -> Result<Expr> {
    let inner = pair.into_inner().next().expect("expr has one child");
    match inner.as_rule() {
        Rule::concat => {
            let parts = inner
                .into_inner()
                .map(build_part)
                .collect::<Result<Vec<_>>>()?;
            Ok(Expr::Concat(parts))
        }
        Rule::atom => Ok(Expr::Part(build_part(inner)?)),
        Rule::call => Ok(Expr::Call(build_call(inner)?)),
        rule => unreachable!("unexpected rule under expr: {rule:?}"),
    }
}

fn build_call(pair: Pair<'_, Rule>) -> Result<Call> {
    let mut inner = pair.into_inner();
    let function = inner
        .next()
        .context("call has no function")?
        .as_str()
        .to_string();
    let argument = build_expr(inner.next().context("call has no argument")?)?;
    Ok(Call {
        function,
        argument: Box::new(argument),
    })
}

fn build_part(pair: Pair<'_, Rule>) -> Result<Part> {
    let inner = pair.into_inner().next().expect("atom has one child");
    match inner.as_rule() {
        Rule::slice => Ok(Part::Slice(build_slice(inner)?)),
        Rule::ident => Ok(Part::Ident(inner.as_str().to_string())),
        rule => unreachable!("unexpected rule under atom: {rule:?}"),
    }
}

fn build_slice(pair: Pair<'_, Rule>) -> Result<Slice> {
    let mut inner = pair.into_inner();
    let name = inner
        .next()
        .expect("slice has an ident child")
        .as_str()
        .to_string();
    let range = inner.next().expect("slice has a range child");
    let mut numbers = range.into_inner();
    let first: u8 = numbers
        .next()
        .expect("range has at least one number")
        .as_str()
        .parse()?;
    let bits = if let Some(second) = numbers.next() {
        let second: u8 = second.as_str().parse()?;
        SliceBits::range(first, second).with_context(|| format!("parsing slice {name}"))?
    } else {
        SliceBits::Bit(first)
    };
    Ok(Slice { name, bits })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ident() {
        assert_eq!(
            "imm12".parse::<Expr>().unwrap(),
            Expr::Part(Part::Ident("imm12".into())),
        );
    }

    #[test]
    fn parses_concat() {
        // AND_64_log_imm's (N :: imms :: immr) -- exercises the
        // multi-atom concat path.
        assert_eq!(
            "(N :: imms :: immr)".parse::<Expr>().unwrap(),
            Expr::Concat(vec![
                Part::Ident("N".into()),
                Part::Ident("imms".into()),
                Part::Ident("immr".into()),
            ]),
        );
    }

    #[test]
    fn parses_slice() {
        assert_eq!(
            "size[0]".parse::<Expr>().unwrap(),
            Expr::Part(Part::Slice(Slice {
                name: "size".into(),
                bits: SliceBits::Bit(0),
            })),
        );
        assert_eq!(
            "cmode[2:1]".parse::<Expr>().unwrap(),
            Expr::Part(Part::Slice(Slice {
                name: "cmode".into(),
                bits: SliceBits::Range { hi: 2, lo: 1 },
            })),
        );
        // [h:h] collapses to Bit so SliceBits::Range stays hi > lo.
        assert_eq!(
            "imm[5:5]".parse::<Expr>().unwrap(),
            Expr::Part(Part::Slice(Slice {
                name: "imm".into(),
                bits: SliceBits::Bit(5),
            })),
        );
    }

    #[test]
    fn lists_whole_fields() {
        // ADR_only_pcreladdr's label.
        assert_eq!(
            "(immhi :: immlo)".parse::<Expr>().unwrap().fields(),
            Some(vec!["immhi", "immlo"]),
        );
        assert_eq!(
            "imm12".parse::<Expr>().unwrap().fields(),
            Some(vec!["imm12"]),
        );
        assert_eq!("(size[0] :: Q)".parse::<Expr>().unwrap().fields(), None,);
    }

    #[test]
    fn parses_call() {
        // UMOV_asimdins_W_w's byte index, from its value table.
        let expr: Expr = "UInt(imm5[4:1])".parse().unwrap();
        assert_eq!(
            expr,
            Expr::Call(Call {
                function: "UInt".into(),
                argument: Box::new(Expr::Part(Part::Slice(Slice {
                    name: "imm5".into(),
                    bits: SliceBits::Range { hi: 4, lo: 1 },
                }))),
            }),
        );
        assert_eq!(expr.fields(), None);
    }

    #[test]
    fn prints_as_parsed() {
        for text in [
            "imm12",
            "(N :: imms :: immr)",
            "size[0]",
            "cmode[2:1]",
            "UInt(imm5[4:1])",
        ] {
            assert_eq!(text.parse::<Expr>().unwrap().to_string(), text);
        }
    }
}
