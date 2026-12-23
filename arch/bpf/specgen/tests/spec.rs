//! The ISA specification derived from the pinned standards.

use std::path::PathBuf;

use bpf_iana::spec::Constraint;
use bpf_specgen::layout;
use bpf_specgen::naming::Tables;
use bpf_specgen::spec::build;
use bpf_specgen::standards::Standards;
use isaspec::{Bounded, Field, FieldType, Module, Primitive, StructType, Type};

/// The pinned standards the build downloaded.
fn standards() -> Standards {
    Standards::read(
        &path_from_env("VARCH_BPF_REGISTRY_PATH"),
        &path_from_env("VARCH_BPF_RFC_XML_PATH"),
    )
    .unwrap_or_else(|err| panic!("{err:#}"))
}

/// The path an environment variable names.
fn path_from_env(name: &str) -> PathBuf {
    PathBuf::from(
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run the build pipeline")),
    )
}

/// The derived module.
fn module() -> Module {
    build(&standards())
        .unwrap_or_else(|err| panic!("{err:#}"))
        .module
}

/// A registry row and the name it takes.
struct NameCase {
    opcode: u8,
    src_reg: Constraint,
    offset: Constraint,
    imm: Constraint,
    name: &'static str,
}

const NAME_CASES: &[NameCase] = &[
    // The 32-bit class.
    NameCase {
        opcode: 0x0c,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0),
        name: "ADD_X_ALU",
    },
    // Two operations on one code, told apart by the offset.
    NameCase {
        opcode: 0x3f,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0),
        name: "DIV_X_ALU64",
    },
    NameCase {
        opcode: 0x3f,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(1),
        imm: Constraint::Fixed(0),
        name: "SDIV_X_ALU64",
    },
    // Source K.
    NameCase {
        opcode: 0x87,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0),
        name: "NEG_K_ALU64",
    },
    // MOV and MOVSX share a code; the offset selects, and the name carries it.
    NameCase {
        opcode: 0xbf,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0),
        name: "MOV_X_ALU64",
    },
    NameCase {
        opcode: 0xbf,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(16),
        imm: Constraint::Fixed(0),
        name: "MOVSX16_X_ALU64",
    },
    NameCase {
        opcode: 0xbf,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(32),
        imm: Constraint::Fixed(0),
        name: "MOVSX32_X_ALU64",
    },
    // The sign-extending moves of the 32-bit class.
    NameCase {
        opcode: 0xbc,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(8),
        imm: Constraint::Fixed(0),
        name: "MOVSX8_X_ALU",
    },
    NameCase {
        opcode: 0xbc,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(16),
        imm: Constraint::Fixed(0),
        name: "MOVSX16_X_ALU",
    },
    // The jump classes.
    NameCase {
        opcode: 0x95,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0),
        name: "EXIT_K_JMP",
    },
    NameCase {
        opcode: 0x06,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "JA_K_JMP32",
    },
    // Three calls share a code and differ by source register.
    NameCase {
        opcode: 0x85,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "CALL0_K_JMP",
    },
    NameCase {
        opcode: 0x85,
        src_reg: Constraint::Fixed(1),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "CALL1_K_JMP",
    },
    NameCase {
        opcode: 0x85,
        src_reg: Constraint::Fixed(2),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "CALL2_K_JMP",
    },
    // The load and store classes, named by mode and size.
    NameCase {
        opcode: 0x61,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0),
        name: "MEM_W_LDX",
    },
    NameCase {
        opcode: 0x72,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Any,
        imm: Constraint::Any,
        name: "MEM_B_ST",
    },
    NameCase {
        opcode: 0x7b,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0),
        name: "MEM_DW_STX",
    },
    // The registry lists a wide load's first word once per source register.
    NameCase {
        opcode: 0x18,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "IMM0_DW_LD",
    },
    NameCase {
        opcode: 0x18,
        src_reg: Constraint::Fixed(6),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "IMM6_DW_LD",
    },
    // It lists the second word once.
    NameCase {
        opcode: 0x00,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "IMM_W_LD",
    },
    // The legacy packet loads.
    NameCase {
        opcode: 0x20,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "ABS_W_LD",
    },
    NameCase {
        opcode: 0x50,
        src_reg: Constraint::Any,
        offset: Constraint::Fixed(0),
        imm: Constraint::Any,
        name: "IND_B_LD",
    },
    // An atomic takes the operation its immediate selects.
    NameCase {
        opcode: 0xc3,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0x00),
        name: "ATOMIC_ADD_W_STX",
    },
    NameCase {
        opcode: 0xdb,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0x01),
        name: "ATOMIC_FETCH_ADD_DW_STX",
    },
    NameCase {
        opcode: 0xc3,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0xa1),
        name: "ATOMIC_FETCH_XOR_W_STX",
    },
    NameCase {
        opcode: 0xdb,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0xe1),
        name: "ATOMIC_XCHG_DW_STX",
    },
    NameCase {
        opcode: 0xc3,
        src_reg: Constraint::Any,
        offset: Constraint::Any,
        imm: Constraint::Fixed(0xf1),
        name: "ATOMIC_CMPXCHG_W_STX",
    },
    // A byte swap takes its width, and a byte order where the class has one.
    NameCase {
        opcode: 0xd4,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0x10),
        name: "END16_LE_ALU",
    },
    NameCase {
        opcode: 0xdc,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0x20),
        name: "END32_BE_ALU",
    },
    NameCase {
        opcode: 0xd7,
        src_reg: Constraint::Fixed(0),
        offset: Constraint::Fixed(0),
        imm: Constraint::Fixed(0x40),
        name: "END64_TO_ALU64",
    },
];

#[test]
fn test_name_cases() {
    let standards = standards();
    let tables = Tables::from_document(&standards.document).unwrap();
    for case in NAME_CASES {
        let row = standards
            .registry
            .iter()
            .find(|row| {
                row.opcode == case.opcode
                    && row.src_reg == case.src_reg
                    && row.offset == case.offset
                    && row.imm == case.imm
            })
            .unwrap_or_else(|| panic!("no row at {:#04x}", case.opcode));
        assert_eq!(
            tables.encoding_name(row).unwrap(),
            case.name,
            "{:#04x}",
            case.opcode
        );
    }
}

#[test]
fn test_derives_every_row() {
    let module = module();
    assert_eq!(module.word_width.bits(), 64);
    assert_eq!(module.entries.len(), 171);
}

#[test]
fn test_classes_partition_opcode() {
    for class in standards().document.classes().unwrap() {
        let parts = layout::opcode_parts(&class.name).unwrap_or_else(|err| panic!("{err:#}"));
        let mut covered = 0;
        for part in parts {
            assert_eq!(
                covered & part.placed_mask(),
                0,
                "{}: {}",
                class.name,
                part.name
            );
            covered |= part.placed_mask();
        }
        assert_eq!(
            covered,
            layout::Field::OPCODE.placed_mask(),
            "{}",
            class.name
        );
    }
}

#[test]
fn test_register_fields_carry_bound() {
    let bound = Bounded::new(4, 10).unwrap();
    let module = module();
    for entry in &module.entries {
        for field in entry.encoding.fields() {
            let expected = match field.name.as_str() {
                "dst_reg" | "src_reg" => Some(bound.clone().into()),
                _ => None,
            };
            assert_eq!(
                field.declared_ty, expected,
                "{}: {}",
                entry.name, field.name
            );
        }
    }
    let register = Type::Struct(StructType {
        name: "Reg".to_string(),
        fields: vec![Field {
            name: "index".to_string(),
            ty: FieldType::Primitive(bound.into()),
        }],
    });
    assert_eq!(module.types, vec![register]);
}

/// An entry with its fixed bits and its operands.
struct EntryCase {
    name: &'static str,
    mask: u64,
    value: u64,
    ir: StructType,
}

fn register(name: &str) -> Field {
    Field {
        name: name.to_string(),
        ty: FieldType::Named("Reg".to_string()),
    }
}

fn bits(name: &str, width: u8) -> Field {
    Field {
        name: name.to_string(),
        ty: FieldType::bits(width),
    }
}

fn signed(name: &str, width: u8) -> Field {
    Field {
        name: name.to_string(),
        ty: FieldType::Primitive(Primitive::signed(width).unwrap()),
    }
}

fn ir(name: &str, fields: Vec<Field>) -> StructType {
    StructType {
        name: name.to_string(),
        fields,
    }
}

fn entry_cases() -> Vec<EntryCase> {
    vec![
        EntryCase {
            name: "ADD_X_ALU64",
            mask: 0xffff_ffff_ffff_00ff,
            value: 0x0000_0000_0000_000f,
            ir: ir("AddXAlu64", vec![register("dst"), register("src")]),
        },
        EntryCase {
            name: "ADD_K_ALU64",
            mask: 0x0000_0000_ffff_f0ff,
            value: 0x0000_0000_0000_0007,
            ir: ir("AddKAlu64", vec![register("dst"), bits("imm", 32)]),
        },
        EntryCase {
            name: "NEG_K_ALU64",
            mask: 0xffff_ffff_ffff_f0ff,
            value: 0x0000_0000_0000_0087,
            ir: ir("NegKAlu64", vec![register("dst")]),
        },
        EntryCase {
            name: "MOVSX8_X_ALU64",
            mask: 0xffff_ffff_ffff_00ff,
            value: 0x0000_0000_0008_00bf,
            ir: ir("Movsx8XAlu64", vec![register("dst"), register("src")]),
        },
        EntryCase {
            name: "SDIV_X_ALU",
            mask: 0xffff_ffff_ffff_00ff,
            value: 0x0000_0000_0001_003c,
            ir: ir("SdivXAlu", vec![register("dst"), register("src")]),
        },
        EntryCase {
            name: "JEQ_K_JMP",
            mask: 0x0000_0000_0000_f0ff,
            value: 0x0000_0000_0000_0015,
            ir: ir(
                "JeqKJmp",
                vec![register("dst"), bits("imm", 32), signed("offset", 16)],
            ),
        },
        EntryCase {
            name: "JA_K_JMP",
            mask: 0xffff_ffff_0000_ffff,
            value: 0x0000_0000_0000_0005,
            ir: ir("JaKJmp", vec![signed("offset", 16)]),
        },
        // A registry row whose description is a note, `call helper function
        // by static ID`, takes its one free field as its operand.
        EntryCase {
            name: "CALL0_K_JMP",
            mask: 0x0000_0000_ffff_ffff,
            value: 0x0000_0000_0000_0085,
            ir: ir("Call0KJmp", vec![bits("imm", 32)]),
        },
        EntryCase {
            name: "CALL1_K_JMP",
            mask: 0x0000_0000_ffff_ffff,
            value: 0x0000_0000_0000_1085,
            ir: ir("Call1KJmp", vec![bits("imm", 32)]),
        },
        EntryCase {
            name: "EXIT_K_JMP",
            mask: u64::MAX,
            value: 0x0000_0000_0000_0095,
            ir: ir("ExitKJmp", vec![]),
        },
        EntryCase {
            name: "MEM_W_LDX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0000_0000_0061,
            ir: ir(
                "MemWLdx",
                vec![register("dst"), register("src"), signed("offset", 16)],
            ),
        },
        // A store names the address before the value it writes.
        EntryCase {
            name: "MEM_W_STX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0000_0000_0063,
            ir: ir(
                "MemWStx",
                vec![register("dst"), signed("offset", 16), register("src")],
            ),
        },
        EntryCase {
            name: "MEM_B_ST",
            mask: 0x0000_0000_0000_f0ff,
            value: 0x0000_0000_0000_0072,
            ir: ir(
                "MemBSt",
                vec![register("dst"), signed("offset", 16), bits("imm", 32)],
            ),
        },
        // A sign-extending load, which the RFC defines outside its appendix.
        EntryCase {
            name: "MEMSX_B_LDX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0000_0000_0091,
            ir: ir(
                "MemsxBLdx",
                vec![register("dst"), register("src"), signed("offset", 16)],
            ),
        },
        EntryCase {
            name: "MEMSX_W_LDX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0000_0000_0081,
            ir: ir(
                "MemsxWLdx",
                vec![register("dst"), register("src"), signed("offset", 16)],
            ),
        },
        EntryCase {
            name: "IMM0_DW_LD",
            mask: 0x0000_0000_ffff_f0ff,
            value: 0x0000_0000_0000_0018,
            ir: ir("Imm0DwLd", vec![register("dst"), bits("imm", 32)]),
        },
        EntryCase {
            name: "IMM6_DW_LD",
            mask: 0x0000_0000_ffff_f0ff,
            value: 0x0000_0000_0000_6018,
            ir: ir("Imm6DwLd", vec![register("dst"), bits("imm", 32)]),
        },
        EntryCase {
            name: "IMM_W_LD",
            mask: 0x0000_0000_ffff_ffff,
            value: 0x0000_0000_0000_0000,
            ir: ir("ImmWLd", vec![bits("imm", 32)]),
        },
        EntryCase {
            name: "ABS_W_LD",
            mask: 0x0000_0000_ffff_ffff,
            value: 0x0000_0000_0000_0020,
            ir: ir("AbsWLd", vec![bits("imm", 32)]),
        },
        // A registry row whose description is a note, `(deprecated,
        // implementation-specific)`, takes its free fields in layout order,
        // least significant first.
        EntryCase {
            name: "IND_W_LD",
            mask: 0x0000_0000_ffff_0fff,
            value: 0x0000_0000_0000_0040,
            ir: ir("IndWLd", vec![register("src"), bits("imm", 32)]),
        },
        EntryCase {
            name: "ATOMIC_ADD_W_STX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0000_0000_00c3,
            ir: ir(
                "AtomicAddWStx",
                vec![register("dst"), signed("offset", 16), register("src")],
            ),
        },
        // A fetching atomic's statement writes `src` first.
        EntryCase {
            name: "ATOMIC_FETCH_ADD_DW_STX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_0001_0000_00db,
            ir: ir(
                "AtomicFetchAddDwStx",
                vec![register("src"), register("dst"), signed("offset", 16)],
            ),
        },
        EntryCase {
            name: "ATOMIC_CMPXCHG_DW_STX",
            mask: 0xffff_ffff_0000_00ff,
            value: 0x0000_00f1_0000_00db,
            ir: ir(
                "AtomicCmpxchgDwStx",
                vec![register("dst"), signed("offset", 16), register("src")],
            ),
        },
        EntryCase {
            name: "END16_LE_ALU",
            mask: 0xffff_ffff_ffff_f0ff,
            value: 0x0000_0010_0000_00d4,
            ir: ir("End16LeAlu", vec![register("dst")]),
        },
        EntryCase {
            name: "END64_TO_ALU64",
            mask: 0xffff_ffff_ffff_f0ff,
            value: 0x0000_0040_0000_00d7,
            ir: ir("End64ToAlu64", vec![register("dst")]),
        },
    ]
}

#[test]
fn test_entry_cases() {
    let entries = module().entries;
    for case in entry_cases() {
        let name = case.name;
        let entry = entries
            .iter()
            .find(|entry| entry.name == name)
            .unwrap_or_else(|| panic!("no entry named {name}"));
        let fixed = entry.encoding.fixed().unwrap();
        assert_eq!(fixed.mask, case.mask, "{name}: mask");
        assert_eq!(fixed.value, case.value, "{name}: value");
        assert_eq!(entry.ir, case.ir, "{name}");
    }
}

/// Words that no entry should match.
///
/// Each takes a valid instruction and sets one field to a value the RFC does
/// not allow. The description lists the word's bytes in memory order, lowest
/// first.
const UNMATCHED_WORDS: &[(u64, &str)] = &[
    // Section 5.5: "a size modifier of W, H, or B".
    (0x0000_0004_0000_0038, "ABS at DW, 38 00 00 00 04 00 00 00"),
    // Section 5.5: "The 'dst_reg' and 'offset' fields were set to zero".
    (
        0x0000_0004_0000_0120,
        "ABS with a destination, 20 01 00 00 04 00 00 00",
    ),
    // Table 12 lists subtypes 0x0 to 0x6.
    (
        0x0000_0005_0000_7118,
        "a wide load of subtype 7, 18 71 00 00 05 00 00 00",
    ),
    // Section 5.3: "The FETCH modifier ... is always set for the complex
    // atomic operations".
    (
        0x0000_00e0_0004_21db,
        "XCHG without FETCH, db 21 04 00 e0 00 00 00",
    ),
    // Tables 10 and 11 give no operation for 0x02.
    (
        0x0000_0002_0004_21db,
        "an atomic of immediate 0x02, db 21 04 00 02 00 00 00",
    ),
    // Section 4.2: "The following widths are supported: 16, 32, and 64."
    (
        0x0000_0008_0000_01d4,
        "a byte swap of width 8, d4 01 00 00 08 00 00 00",
    ),
    (
        0x0000_0080_0000_01d7,
        "a byte swap of width 128, d7 01 00 00 80 00 00 00",
    ),
    // Section 4.2: "For ALU64, the 1-bit source operand field in the opcode
    // is reserved and MUST be set to 0."
    (
        0x0000_0010_0000_01df,
        "an ALU64 byte swap with its source bit set, df 01 00 00 10 00 00 00",
    ),
    // Section 5.2: "Where '<size>' is one of: B, H, or W".
    (
        0x0000_0000_0004_2199,
        "MEMSX at DW, 99 21 04 00 00 00 00 00",
    ),
];

#[test]
fn test_unmatched_words() {
    let module = module();
    for (word, what) in UNMATCHED_WORDS {
        for entry in &module.entries {
            let fixed = entry.encoding.fixed().unwrap();
            assert_ne!(
                word & fixed.mask,
                fixed.value,
                "{what} matches {}",
                entry.name
            );
        }
    }
}
