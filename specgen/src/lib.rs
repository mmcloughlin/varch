//! Derive `isaspec` building blocks from the MRA data.

use anyhow::{Context, Result, bail};
use isaspec::{Encoding, Segment};
use mra::spec::{Bit, BitSetting, FieldSettings, InstClass, Mask, Pattern, Setting};

/// Produce the encoding layout for `encoding` within `iclass`.
///
/// The iclass-level regdiagram is merged with the encoding's
/// per-field overlays; the merged regdiagram is projected one
/// segment per box, MSB-first.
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
            Ok(Segment {
                lsb: fs.field.shift().context("field position")?.try_into()?,
                width: fs.field.width.try_into()?,
                name: fs.field.name.clone(),
                value: setting_mask(&fs.setting)?.to_string(),
            })
        })
        .collect::<Result<_>>()?;
    Ok(Encoding { segments })
}

/// Project a regdiagram-box [`Setting`] to a [`Mask`].
///
/// Bails on bit settings the layout does not yet model: should-be
/// bits, negated cell-level constraints, and per-bit Z/N markers.
fn setting_mask(setting: &Setting) -> Result<Mask> {
    match setting {
        Setting::Bits { bits } => {
            let bits: Vec<Bit> = bits
                .iter()
                .map(|b| match b {
                    BitSetting::Zero => Ok(Bit::Zero),
                    BitSetting::One => Ok(Bit::One),
                    BitSetting::Placeholder | BitSetting::Empty => Ok(Bit::Any),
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
