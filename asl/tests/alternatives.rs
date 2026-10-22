//! The profile's alternatives against Arm's definitions.
//!
//! Each alternative is checked by an ASL program that calls it and the
//! original, under the reference implementation.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;

use common::{aslref_path, target_machine};

/// Directory holding the check programs.
const DATA_PATH: &str = "tests/data/alternatives";

/// Where the named file of the check programs lives.
fn data_path(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(DATA_PATH)
        .join(name)
}

/// `DecodeBitMasksBySize` on every input Arm's definition accepts.
#[test]
fn test_decode_bit_masks() {
    let mut machine = target_machine();
    machine.sources.push(data_path("decode_bit_masks.asl"));
    machine.patches.push(data_path("undefined.asl"));
    let output = Command::new(aslref_path())
        .args(machine.aslref_args())
        .output()
        .unwrap();

    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "{stdout}{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        stdout,
        "M=64 compared=16384 undefined=640\nM=32 compared=8192 undefined=576\n"
    );
}
