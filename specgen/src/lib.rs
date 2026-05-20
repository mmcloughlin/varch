//! Derive `isaspec` building blocks from the MRA data.

pub mod operand;

use anyhow::{Context, Result, bail};
use isaspec::{Encoding, Segment};
use mra::spec::{Bit, BitSetting, FieldSettings, InstClass, Mask, Pattern, Setting};

/// Encoding layout for `encoding` within `iclass`.
pub fn compose_encoding(iclass: &InstClass, encoding: &mra::spec::Encoding) -> Result<Encoding> {
    let merged = FieldSettings::merge(&iclass.reg_diagram.field_settings, &encoding.field_settings)
        .with_context(|| {
            format!(
                "merge encoding `{}` in iclass `{}`",
                encoding.name, iclass.id
            )
        })?;
    let segments = merged
        .fields
        .iter()
        .map(|fs| {
            let mask = setting_mask(&fs.setting).with_context(|| {
                format!(
                    "field `{}`",
                    fs.field.name.as_deref().unwrap_or("<unnamed>")
                )
            })?;
            Ok(Segment {
                lsb: fs.field.shift().context("field position")?.try_into()?,
                width: mask.bits.len().try_into()?,
                name: fs.field.name.clone(),
                value: mask.to_string(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(Encoding { segments })
}

/// Project a [`Setting`] to a [`Mask`].
///
/// Bails on bit settings the layout does not yet model: should-be
/// bits, negated cell-level constraints, per-bit Z/N markers, and
/// unrefined placeholders that survived the merge (which typically
/// indicates a missing encoding overlay).
fn setting_mask(setting: &Setting) -> Result<Mask> {
    match setting {
        Setting::Bits { bits } => {
            let bits: Vec<Bit> = bits
                .iter()
                .map(|b| match b {
                    BitSetting::Zero => Ok(Bit::Zero),
                    BitSetting::One => Ok(Bit::One),
                    BitSetting::Empty => Ok(Bit::Any),
                    BitSetting::Placeholder => bail!("unrefined placeholder bit"),
                    BitSetting::ShouldBeZero | BitSetting::ShouldBeOne => {
                        bail!("should-be bits not yet supported")
                    }
                    BitSetting::NotZero | BitSetting::NotOne => {
                        bail!("negated bits not yet supported")
                    }
                })
                .collect::<Result<_>>()?;
            Ok(Mask { bits })
        }
        Setting::Variable { width, pattern } => match pattern {
            Pattern::Mask(m) => Ok(m.clone()),
            Pattern::Not(_) => bail!("!= constraints not yet supported"),
            Pattern::Any => Ok(Mask::any(*width)),
        },
    }
}
