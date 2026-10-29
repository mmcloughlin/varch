//! Convert `mra::spec` values into isaspec types.

use anyhow::{Context, Result, bail};
use isaspec::{Bit, BitPattern, Discriminator, Excludes, Predicate, Refined, SegmentType};
use mra::spec::{BitSetting, Field, Mask, Pattern, Setting};

/// Convert an MRA bit [`Mask`] into an isaspec [`BitPattern`].
pub(crate) fn bit_pattern(mask: &Mask) -> Result<BitPattern> {
    BitPattern::from_bits(
        mask.bits
            .iter()
            .map(|bit| match bit {
                mra::spec::Bit::Zero => Bit::Zero,
                mra::spec::Bit::One => Bit::One,
                mra::spec::Bit::Any => Bit::Any,
            })
            .collect(),
    )
}

/// An MRA [`Field`] as a decode-tree [`Discriminator`].
pub(crate) fn discriminator(field: &Field) -> Result<Discriminator> {
    Ok(Discriminator {
        name: field.name.clone().context("decode field has no name")?,
        lsb: field.shift()?.try_into()?,
        width: field.width.try_into()?,
    })
}

/// Fit a decode [`Pattern`] into a column of `width` bits.
///
/// Errors if a fixed mask does not span the column exactly.
pub(crate) fn column_pattern(pattern: &Pattern, width: u8) -> Result<BitPattern> {
    let bits = match pattern {
        Pattern::Mask(mask) => bit_pattern(mask)?,
        Pattern::Any => BitPattern::any(width)?,
        Pattern::Not(_) => bail!("exclusion (!= pattern) in a decode guard is not yet supported"),
    };
    if bits.width() != width {
        bail!(
            "decode pattern width {} does not fit a {width}-bit column",
            bits.width(),
        );
    }
    Ok(bits)
}

/// The type a [`Setting`] states: a box of negated cells excludes the pattern
/// they spell, and a box written `!=` the pattern it names.
///
/// For example, `Z N N` excludes `011`, and `!= 11xxx` the values 24 to 31.
pub(crate) fn setting_type(setting: &Setting) -> Result<Option<SegmentType>> {
    let Pattern::Not(excluded) = setting.pattern()? else {
        return Ok(None);
    };
    Ok(Some(SegmentType::Refined(Refined {
        predicate: Predicate::Excludes(Excludes {
            pattern: bit_pattern(&excluded)?,
        }),
    })))
}

/// Project a [`Setting`] to an isaspec [`BitPattern`].
///
/// A box of negated bits, or one written `!= 11xxx`, is a free pattern, and
/// [`setting_type`] provides the refined type expressing the exclusion. Bails
/// on a setting the layout does not model.
pub(crate) fn setting_pattern(setting: &Setting) -> Result<BitPattern> {
    match setting {
        Setting::Bits { bits } => {
            if let Pattern::Not(_) = setting.pattern()? {
                return BitPattern::any(bits.len().try_into()?);
            }
            BitPattern::from_bits(
                bits.iter()
                    .map(|b| match b {
                        BitSetting::Zero => Ok(Bit::Zero),
                        BitSetting::One => Ok(Bit::One),
                        BitSetting::Empty | BitSetting::Placeholder => Ok(Bit::Any),
                        BitSetting::ShouldBeZero => Ok(Bit::ShouldBeZero),
                        BitSetting::ShouldBeOne => Ok(Bit::ShouldBeOne),
                        BitSetting::NotZero | BitSetting::NotOne => {
                            bail!("negated bits beside others")
                        }
                    })
                    .collect::<Result<_>>()?,
            )
        }
        Setting::Variable { width, pattern } => match pattern {
            Pattern::Mask(m) => bit_pattern(m),
            Pattern::Not(_) | Pattern::Any => BitPattern::any((*width).try_into()?),
        },
    }
}
