//! Typed access to the BPF conformance suite's tests.

use std::fs;
use std::path::Path;

use anyhow::{Context as _, Result, bail};
use itertools::Itertools as _;
use serde::{Deserialize, Serialize};

/// The BPF conformance suite's tests.
#[derive(Debug, Clone)]
pub struct Suite {
    tests: Vec<Test>,
}

impl Suite {
    /// Read the tests from an export.
    pub fn read(path: impl AsRef<Path>) -> Result<Suite> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).with_context(|| format!("read {}", path.display()))?;
        let tests = serde_json::Deserializer::from_str(&text)
            .into_iter::<Test>()
            .collect::<Result<Vec<_>, _>>()
            .with_context(|| format!("parse {}", path.display()))?;
        if let Some(name) = tests.iter().map(|test| &test.name).duplicates().next() {
            bail!("{}: two tests named {name}", path.display());
        }
        Ok(Suite { tests })
    }

    /// Every test, in the export's order.
    pub fn tests(&self) -> &[Test] {
        &self.tests
    }

    /// The test with this name.
    pub fn test(&self, name: &str) -> Option<&Test> {
        self.tests.iter().find(|test| test.name == name)
    }
}

/// A program from the conformance suite and its expected result.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Test {
    /// The test's name.
    pub name: String,
    /// The program as 64-bit words.
    ///
    /// A word is the instruction's eight bytes read little-endian. A wide
    /// instruction takes two words.
    #[serde(with = "words")]
    pub program: Vec<u64>,
    /// The program's initial memory.
    pub memory: Vec<u8>,
    /// The value the program must leave in `r0`.
    #[serde(with = "hex")]
    pub result: u64,
}

/// A 64-bit value as a `0x`-prefixed hexadecimal string.
mod hex {
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes the field by reference"
    )]
    pub(crate) fn serialize<S: Serializer>(value: &u64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(&format_args!("{value:#x}"))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
        super::parse_hex(&String::deserialize(deserializer)?).map_err(D::Error::custom)
    }
}

/// Instruction words as 16-digit `0x`-prefixed hexadecimal strings.
mod words {
    use serde::de::Error as _;
    use serde::{Deserialize, Deserializer, Serializer};

    pub(crate) fn serialize<S: Serializer>(
        words: &[u64],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(words.iter().map(|word| format!("{word:#018x}")))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<u64>, D::Error> {
        Vec::<String>::deserialize(deserializer)?
            .iter()
            .map(|text| super::parse_hex(text))
            .collect::<Result<_, _>>()
            .map_err(D::Error::custom)
    }
}

fn parse_hex(text: &str) -> Result<u64, String> {
    let digits = text
        .strip_prefix("0x")
        .ok_or_else(|| format!("{text:?} has no 0x prefix"))?;
    u64::from_str_radix(digits, 16).map_err(|error| format!("{text:?}: {error}"))
}
