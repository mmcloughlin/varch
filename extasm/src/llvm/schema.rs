//! Schema for the LLVM driver's JSON output records.

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Assembly {
    pub(super) input: String,
    pub(super) instructions: Vec<PrintedInstruction>,
    pub(super) diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Disassembly {
    #[serde(with = "hex")]
    pub(super) input: Vec<u8>,
    /// Number of bytes the decoder read.
    pub(super) size: usize,
    pub(super) status: DecodeStatus,
    pub(super) instruction: Option<PrintedInstruction>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PrintedInstruction {
    pub(super) text: String,
    #[serde(with = "hex")]
    pub(super) encoding: Vec<u8>,
    /// Number of fields the encoder left for a symbol's value.
    pub(super) fixups: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Diagnostic {
    pub(super) kind: DiagnosticKind,
    pub(super) message: String,
}

#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum DiagnosticKind {
    Error,
    Warning,
    Remark,
    Note,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum DecodeStatus {
    Success,
    SoftFail,
    Fail,
}

/// Bytes written as two hexadecimal digits each.
mod hex {
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer};

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u8>, D::Error> {
        let hex = String::deserialize(deserializer)?;
        let (pairs, []) = hex.as_bytes().as_chunks::<2>() else {
            return Err(D::Error::custom(format!(
                "{hex:?} has an odd number of hex digits"
            )));
        };
        pairs
            .iter()
            .map(|pair| {
                let pair = str::from_utf8(pair).map_err(D::Error::custom)?;
                u8::from_str_radix(pair, 16).map_err(D::Error::custom)
            })
            .collect()
    }
}
