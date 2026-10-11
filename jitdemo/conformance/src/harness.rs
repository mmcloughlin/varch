//! Construct executable harnesses for running JIT-compiled code.

use std::ops::Range;

use anyhow::{Context, Result, anyhow, ensure};
use object::{Architecture, Object, ObjectKind, ObjectSection};

// Assembled from `harness/harness.s`.
const HARNESS: &[u8] = include_bytes!("../harness/harness.elf");

/// Harness's section for JIT code.
const JIT_CODE_SECTION: &str = ".jitcode";

/// Harness's section for the code's memory.
const JIT_MEMORY_SECTION: &str = ".jitmemory";

/// Harness's section for the memory's length.
const JIT_MEMORY_SIZE_SECTION: &str = ".jitmemorysize";

/// A static AArch64 Linux executable that calls code placed in it.
///
/// The code is called with a memory placed beside it and a stack. When the
/// code returns the harness reports the final state of `x0` to standard output
/// and exits.
#[derive(Debug)]
pub struct Harness {
    /// The file range of the code region.
    code: Range<usize>,
    /// The file range of the memory region.
    memory: Range<usize>,
    /// The file range of the memory's length.
    memory_size: Range<usize>,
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

        // Locate the sections written per program.
        let code = section_range(&file, JIT_CODE_SECTION)?;
        let memory = section_range(&file, JIT_MEMORY_SECTION)?;
        let memory_size = section_range(&file, JIT_MEMORY_SIZE_SECTION)?;
        ensure!(
            memory_size.len() == size_of::<u64>(),
            "the harness's {JIT_MEMORY_SIZE_SECTION} section is {} bytes where a length is 8",
            memory_size.len(),
        );

        Ok(Harness {
            code,
            memory,
            memory_size,
        })
    }

    /// Build an executable to run `code` under the harness, over `memory`.
    pub fn executable(&self, code: &[u32], memory: &[u8]) -> Result<Vec<u8>> {
        let mut executable = HARNESS.to_vec();

        // Place the code.
        let bytes: Vec<u8> = code.iter().flat_map(|word| word.to_le_bytes()).collect();
        ensure!(
            bytes.len() < self.code.len(),
            "the {}-byte code is too large for the harness's {}-byte region",
            bytes.len(),
            self.code.len(),
        );
        executable[self.code.start..][..bytes.len()].copy_from_slice(&bytes);

        // Place the memory and its length.
        ensure!(
            memory.len() <= self.memory.len(),
            "the {}-byte memory is too large for the harness's {}-byte region",
            memory.len(),
            self.memory.len(),
        );
        executable[self.memory.start..][..memory.len()].copy_from_slice(memory);
        let size = u64::try_from(memory.len())?;
        executable[self.memory_size.clone()].copy_from_slice(&size.to_le_bytes());

        Ok(executable)
    }
}

/// The file range of the harness's section `name`.
fn section_range(file: &object::File<'_>, name: &str) -> Result<Range<usize>> {
    let section = file
        .section_by_name(name)
        .with_context(|| format!("the harness has no {name} section"))?;
    let (offset, size) = section
        .file_range()
        .with_context(|| format!("the harness's {name} section has no contents"))?;
    let start = usize::try_from(offset)?;
    Ok(start..start + usize::try_from(size)?)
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
    fn test_code_region_is_ret() {
        let harness = Harness::new().unwrap();
        let region = words(&HARNESS[harness.code]);
        assert!(!region.is_empty());
        assert!(region.iter().all(|&word| word == RET));
    }

    #[test]
    fn test_places_code() {
        let harness = Harness::new().unwrap();
        let start = harness.code.start;
        let executable = harness.executable(&[0xd280_0020], &[]).unwrap();
        assert_eq!(words(&executable[start..][..8]), [0xd280_0020, RET]);
        assert_eq!(executable[..start], HARNESS[..start]);
        assert_eq!(executable[start + 4..], HARNESS[start + 4..]);
    }

    #[test]
    fn test_rejects_full_code_region() {
        let harness = Harness::new().unwrap();
        let code = vec![0xd280_0020; harness.code.len() / 4];
        assert!(harness.executable(&code, &[]).is_err());
    }

    #[test]
    fn test_memory_region_is_fill() {
        let harness = Harness::new().unwrap();
        assert!(HARNESS[harness.memory].iter().all(|&byte| byte == 0xa5));
    }

    #[test]
    fn test_places_memory() {
        let harness = Harness::new().unwrap();
        let executable = harness.executable(&[], &[0xaa, 0xbb, 0x11]).unwrap();
        assert_eq!(executable[harness.memory.start..][..3], [0xaa, 0xbb, 0x11]);
        assert_eq!(executable[harness.memory_size.clone()], 3_u64.to_le_bytes());

        // Every other byte is the harness's.
        for (i, (byte, original)) in executable.iter().zip(HARNESS).enumerate() {
            if !harness.memory.contains(&i) && !harness.memory_size.contains(&i) {
                assert_eq!(byte, original, "byte {i}");
            }
        }
    }

    #[test]
    fn test_rejects_oversized_memory() {
        let harness = Harness::new().unwrap();
        let size = harness.memory.len();
        assert!(harness.executable(&[], &vec![0; size]).is_ok());
        assert!(harness.executable(&[], &vec![0; size + 1]).is_err());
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
