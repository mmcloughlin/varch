//! The names the join gives the registry's rows.

use bpf_specgen::layout::{CLASS, CODE};
use bpf_specgen::name::Names;
use bpfiana::spec::Constraint;

mod common;

use common::Sources;

/// The class values of ALU and ALU64, per RFC 9669 Table 3.
const ARITHMETIC_CLASSES: [u64; 2] = [0x4, 0x7];

/// The code of the byte swap operation, per RFC 9669 Table 5.
const BYTE_SWAP: u64 = 0xd;

#[test]
fn test_names_arithmetic_rows() {
    let sources = Sources::open();
    let names = Names::read(&sources.document).unwrap();
    let named: Vec<String> = sources
        .registry
        .iter()
        .filter_map(|row| names.encoding(row).unwrap())
        .collect();
    assert_eq!(named.len(), 63);

    // Every name is distinct, since a name is what every identifier
    // downstream is derived from.
    let mut distinct = named.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(distinct.len(), named.len(), "two rows share a name");
}

#[test]
fn test_leaves_byte_swaps_unnamed() {
    let sources = Sources::open();
    let names = Names::read(&sources.document).unwrap();
    let unnamed: Vec<u8> = sources
        .registry
        .iter()
        .filter(|row| ARITHMETIC_CLASSES.contains(&CLASS.extract(u64::from(row.opcode))))
        .filter(|row| names.encoding(row).unwrap().is_none())
        .map(|row| row.opcode)
        .collect();
    assert_eq!(unnamed.len(), 9);
    assert!(
        unnamed
            .iter()
            .all(|opcode| CODE.extract(u64::from(*opcode)) == BYTE_SWAP),
        "{unnamed:#x?}"
    );
}

/// Rows by opcode and pinned offset, and the name each takes: the two forms
/// of an addition, the two compiler encodings, unsigned against signed
/// division, negation with no source, the move and its sign-extending
/// widths, and the return in a class this does not name.
const EXEMPLARS: &[(u8, u32, Option<&str>)] = &[
    (0x0f, 0, Some("ADD_X_ALU64")),
    (0x07, 0, Some("ADD_K_ALU64")),
    (0x0c, 0, Some("ADD_X_ALU")),
    (0x2f, 0, Some("MUL_X_ALU64")),
    (0x3f, 0, Some("DIV_X_ALU64")),
    (0x3f, 1, Some("SDIV_X_ALU64")),
    (0x87, 0, Some("NEG_K_ALU64")),
    (0xbf, 0, Some("MOV_X_ALU64")),
    (0xbf, 8, Some("MOVSX8_X_ALU64")),
    (0xbf, 16, Some("MOVSX16_X_ALU64")),
    (0xbf, 32, Some("MOVSX32_X_ALU64")),
    (0xbc, 8, Some("MOVSX8_X_ALU")),
    (0xbc, 16, Some("MOVSX16_X_ALU")),
    (0x95, 0, None),
];

#[test]
fn test_names_exemplars() {
    let sources = Sources::open();
    let names = Names::read(&sources.document).unwrap();
    for &(opcode, offset, expected) in EXEMPLARS {
        let row = sources
            .registry
            .iter()
            .find(|row| row.opcode == opcode && row.offset == Constraint::Fixed(offset))
            .unwrap_or_else(|| panic!("no row at {opcode:#04x} with offset {offset}"));
        assert_eq!(
            names.encoding(row).unwrap().as_deref(),
            expected,
            "{opcode:#04x}"
        );
    }
}
