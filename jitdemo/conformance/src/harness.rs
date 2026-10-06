//! Construct executable harnesses for running JIT-compiled code.

use std::ops::Range;

use anyhow::{Context, Result, anyhow, ensure};
use object::{Architecture, Object, ObjectKind, ObjectSection};

// Assembled from `harness/harness.s`.
const HARNESS: &[u8] = include_bytes!("../harness/harness.elf");

/// Harness's section for JIT code.
const JIT_CODE_SECTION: &str = ".jitcode";

/// A static AArch64 Linux executable that calls code placed in it.
///
/// When the code returns, it reports the final state of `x0` to standard output
/// and exits.
#[derive(Debug)]
pub struct Harness {
    /// The file range the code goes in.
    region: Range<usize>,
}

/// The machine's state when the code returns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Snapshot {
    /// The value in `x0`.
    pub x0: u64,
}

impl Harness {
    /// The harness executable.
    pub fn new() -> Result<Harness> {
        // Parse the harness executable.
        let file = object::File::parse(HARNESS).context("parse the harness")?;
        ensure!(
            file.architecture() == Architecture::Aarch64,
            "the harness is for {:?} not AArch64",
            file.architecture(),
        );
        ensure!(
            file.kind() == ObjectKind::Executable,
            "the harness is {:?} not an executable",
            file.kind(),
        );

        // Locate the byte range of the JIT code section.
        let section = file
            .section_by_name(JIT_CODE_SECTION)
            .with_context(|| format!("the harness has no {JIT_CODE_SECTION} section"))?;
        let (offset, size) = section
            .file_range()
            .with_context(|| format!("the harness's {JIT_CODE_SECTION} section has no contents"))?;
        let start = usize::try_from(offset)?;
        let end = start + usize::try_from(size)?;

        Ok(Harness { region: start..end })
    }

    /// Build an executable to run `code` under the harness.
    pub fn executable(&self, code: &[u32]) -> Result<Vec<u8>> {
        let bytes: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
        ensure!(
            bytes.len() < self.region.len(),
            "the {}-byte code is too large for the harness's {}-byte region",
            bytes.len(),
            self.region.len(),
        );
        let mut executable = HARNESS.to_vec();
        executable[self.region.start..][..bytes.len()].copy_from_slice(&bytes);
        Ok(executable)
    }
}

/// Reads snapshot from harness standard output.
impl TryFrom<&[u8]> for Snapshot {
    type Error = anyhow::Error;

    fn try_from(bytes: &[u8]) -> Result<Snapshot> {
        let x0 = <[u8; 8]>::try_from(bytes)
            .map_err(|_| anyhow!("{} bytes where a snapshot is 8", bytes.len()))?;
        Ok(Snapshot {
            x0: u64::from_le_bytes(x0),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ret`.
    const RET: u32 = 0xd65f_03c0;

    fn words(bytes: &[u8]) -> Vec<u32> {
        let (words, rest) = bytes.as_chunks::<4>();
        assert!(rest.is_empty());
        words.iter().map(|&word| u32::from_le_bytes(word)).collect()
    }

    #[test]
    fn test_region_is_ret() {
        let harness = Harness::new().unwrap();
        let region = words(&HARNESS[harness.region]);
        assert!(!region.is_empty());
        assert!(region.iter().all(|&word| word == RET));
    }

    #[test]
    fn test_places_code() {
        let harness = Harness::new().unwrap();
        let start = harness.region.start;
        let executable = harness.executable(&[0xd280_0020]).unwrap();
        assert_eq!(words(&executable[start..][..8]), [0xd280_0020, RET]);
        assert_eq!(executable[..start], HARNESS[..start]);
        assert_eq!(executable[start + 4..], HARNESS[start + 4..]);
    }

    #[test]
    fn test_rejects_full_region() {
        let harness = Harness::new().unwrap();
        let code = vec![0xd280_0020; harness.region.len() / 4];
        assert!(harness.executable(&code).is_err());
    }

    #[test]
    fn test_reads_snapshot() {
        let bytes = 0x1_0000_0004_u64.to_le_bytes();
        let snapshot = Snapshot::try_from(&bytes[..]).unwrap();
        assert_eq!(snapshot, Snapshot { x0: 0x1_0000_0004 });
        assert!(Snapshot::try_from(&bytes[..7]).is_err());
        assert!(Snapshot::try_from(&[0; 9][..]).is_err());
    }
}
