//! Parser for the MRA `encodedin` attribute.

use std::str::FromStr;

use anyhow::{Context, Result, anyhow, bail};
use pest::Parser as _;
use pest::iterators::Pair;
use pest_derive::Parser;

use crate::spec::FieldSettings;

#[derive(Parser)]
#[grammar = "src/encodedin.pest"]
struct EncodedInParser;

/// Parsed form of an MRA `encodedin` expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EncodedIn {
    /// Single field name.
    Ident(String),
    /// Bit slice from a named field.
    Slice(Slice),
    /// Bit-string concatenation of two or more sub-expressions.
    Concat(Vec<EncodedIn>),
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

    /// Width in bits.
    pub fn width(&self) -> u8 {
        match *self {
            SliceBits::Bit(_) => 1,
            SliceBits::Range { hi, lo } => {
                hi.checked_sub(lo).expect("Range invariant: hi > lo") + 1
            }
        }
    }
}

impl EncodedIn {
    /// The field this reads in full.
    pub fn as_field(&self) -> Option<&str> {
        match self {
            EncodedIn::Ident(name) => Some(name),
            EncodedIn::Slice(_) | EncodedIn::Concat(_) => None,
        }
    }

    /// Width in bits, derived by looking up `Ident` leaves in
    /// `field_settings` and dispatching to `Slice::width` for
    /// slice leaves.
    pub fn width(&self, field_settings: &FieldSettings) -> Result<u8> {
        match self {
            EncodedIn::Ident(name) => {
                let setting = field_settings
                    .field(name)
                    .ok_or_else(|| anyhow!("field `{name}` not in field settings"))?;
                Ok(setting.setting.width().try_into()?)
            }
            EncodedIn::Slice(slice) => {
                field_settings
                    .field(&slice.name)
                    .ok_or_else(|| anyhow!("field `{}` not in field settings", slice.name))?;
                Ok(slice.bits.width())
            }
            EncodedIn::Concat(parts) => {
                let mut total: u32 = 0;
                for part in parts {
                    total += u32::from(part.width(field_settings)?);
                }
                Ok(total.try_into()?)
            }
        }
    }
}

impl FromStr for EncodedIn {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let mut pairs = EncodedInParser::parse(Rule::encoded_in, s)?;
        let top = pairs.next().expect("encoded_in always yields one pair");
        let expr = top
            .into_inner()
            .find(|p| p.as_rule() == Rule::expr)
            .expect("encoded_in has an expr child");
        build_expr(expr)
    }
}

fn build_expr(pair: Pair<'_, Rule>) -> Result<EncodedIn> {
    let inner = pair.into_inner().next().expect("expr has one child");
    match inner.as_rule() {
        Rule::concat => {
            let parts = inner
                .into_inner()
                .map(build_atom)
                .collect::<Result<Vec<_>>>()?;
            Ok(EncodedIn::Concat(parts))
        }
        Rule::atom => build_atom(inner),
        rule => unreachable!("unexpected rule under expr: {rule:?}"),
    }
}

fn build_atom(pair: Pair<'_, Rule>) -> Result<EncodedIn> {
    let inner = pair.into_inner().next().expect("atom has one child");
    match inner.as_rule() {
        Rule::slice => Ok(EncodedIn::Slice(build_slice(inner)?)),
        Rule::ident => Ok(EncodedIn::Ident(inner.as_str().to_string())),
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
            "imm12".parse::<EncodedIn>().unwrap(),
            EncodedIn::Ident("imm12".into()),
        );
    }

    #[test]
    fn parses_concat() {
        // AND_64_log_imm's (N :: imms :: immr) -- exercises the
        // multi-atom concat path.
        assert_eq!(
            "(N :: imms :: immr)".parse::<EncodedIn>().unwrap(),
            EncodedIn::Concat(vec![
                EncodedIn::Ident("N".into()),
                EncodedIn::Ident("imms".into()),
                EncodedIn::Ident("immr".into()),
            ]),
        );
    }

    #[test]
    fn parses_slice() {
        assert_eq!(
            "size[0]".parse::<EncodedIn>().unwrap(),
            EncodedIn::Slice(Slice {
                name: "size".into(),
                bits: SliceBits::Bit(0),
            }),
        );
        assert_eq!(
            "cmode[2:1]".parse::<EncodedIn>().unwrap(),
            EncodedIn::Slice(Slice {
                name: "cmode".into(),
                bits: SliceBits::Range { hi: 2, lo: 1 },
            }),
        );
        // [h:h] collapses to Bit so SliceBits::Range stays hi > lo.
        assert_eq!(
            "imm[5:5]".parse::<EncodedIn>().unwrap(),
            EncodedIn::Slice(Slice {
                name: "imm".into(),
                bits: SliceBits::Bit(5),
            }),
        );
    }

    #[test]
    fn as_field() {
        for (s, want) in [
            ("imm12", Some("imm12")),
            ("size[0]", None),
            ("(N :: imms :: immr)", None),
        ] {
            assert_eq!(s.parse::<EncodedIn>().unwrap().as_field(), want, "{s}");
        }
    }
}
