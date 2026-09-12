//! Convert `mra::spec` values into isaspec types.

use anyhow::{Context, Result, bail};
use isaspec::{Bit, BitPattern, Discriminator, Encoding, Segment};
use mra::spec::{BitSetting, Field, FieldSettings, Mask, Pattern, Setting};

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

/// Convert merged [`FieldSettings`] into an isaspec [`Encoding`].
pub(crate) fn encoding(field_settings: &FieldSettings) -> Result<Encoding> {
    let segments = field_settings
        .fields
        .iter()
        .map(|fs| {
            let value = setting_pattern(&fs.setting).with_context(|| {
                format!(
                    "field `{}`",
                    fs.field.name.as_deref().unwrap_or("<unnamed>")
                )
            })?;
            Ok(Segment {
                lsb: fs.field.shift().context("field position")?.try_into()?,
                name: fs.field.name.clone(),
                value,
                ty: None,
            })
        })
        .collect::<Result<_>>()?;
    Ok(Encoding { segments })
}

/// Project a [`Setting`] to an isaspec [`BitPattern`].
///
/// Bails on bit settings the layout does not yet model: negated
/// cell-level constraints, per-bit Z/N markers, and unrefined
/// placeholders that survived the merge (which typically indicates a
/// missing encoding overlay).
fn setting_pattern(setting: &Setting) -> Result<BitPattern> {
    match setting {
        Setting::Bits { bits } => BitPattern::from_bits(
            bits.iter()
                .map(|b| match b {
                    BitSetting::Zero => Ok(Bit::Zero),
                    BitSetting::One => Ok(Bit::One),
                    BitSetting::Empty => Ok(Bit::Any),
                    BitSetting::ShouldBeZero => Ok(Bit::ShouldBeZero),
                    BitSetting::ShouldBeOne => Ok(Bit::ShouldBeOne),
                    BitSetting::Placeholder => bail!("unrefined placeholder bit"),
                    BitSetting::NotZero | BitSetting::NotOne => {
                        bail!("negated bits not yet supported")
                    }
                })
                .collect::<Result<_>>()?,
        ),
        Setting::Variable { width, pattern } => match pattern {
            Pattern::Mask(m) => bit_pattern(m),
            Pattern::Not(_) => bail!("!= constraints not yet supported"),
            Pattern::Any => BitPattern::any((*width).try_into()?),
        },
    }
}
