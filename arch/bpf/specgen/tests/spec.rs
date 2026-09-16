//! The specification derived from the pinned registry and document.

use std::path::PathBuf;

use bpf_specgen::layout;
use bpf_specgen::name::Tables;
use bpfiana::spec::{Constraint, Instruction};
use bpfrfc::spec::Document;
use isaspec::{Field, FieldType, Module, Primitive, StructType, Type};

/// The two published sources an entry is derived from.
struct Sources {
    registry: Vec<Instruction>,
    document: Document,
}

impl Sources {
    /// Opens the pinned registry and RFC the build downloaded.
    fn open() -> Sources {
        let registry = bpfiana::xml::read(path_from_env("BIASM_BPF_REGISTRY_PATH"))
            .unwrap_or_else(|err| panic!("{err:#}"));
        let rfc = bpfrfc::xml::read(path_from_env("BIASM_BPF_RFC_XML_PATH"))
            .unwrap_or_else(|err| panic!("{err:#}"));
        Sources {
            registry: bpfiana::spec::instructions(&registry)
                .unwrap_or_else(|err| panic!("{err:#}")),
            document: Document::from_xml(&rfc).unwrap_or_else(|err| panic!("{err:#}")),
        }
    }

    /// The whole derived specification.
    fn module(&self) -> Module {
        bpf_specgen::spec::module(&self.registry, &self.document)
            .unwrap_or_else(|err| panic!("{err:#}"))
    }
}

/// The path an environment variable names.
fn path_from_env(name: &str) -> PathBuf {
    PathBuf::from(
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run the build pipeline")),
    )
}

/// A row by opcode and pinned offset, and the name it takes.
struct NameCase {
    opcode: u8,
    offset: u32,
    name: Option<&'static str>,
}

const NAME_CASES: &[NameCase] = &[
    // The 32-bit class.
    NameCase {
        opcode: 0x0c,
        offset: 0,
        name: Some("ADD_X_ALU"),
    },
    // Two operations on one code, told apart by the offset.
    NameCase {
        opcode: 0x3f,
        offset: 0,
        name: Some("DIV_X_ALU64"),
    },
    NameCase {
        opcode: 0x3f,
        offset: 1,
        name: Some("SDIV_X_ALU64"),
    },
    // Source K.
    NameCase {
        opcode: 0x87,
        offset: 0,
        name: Some("NEG_K_ALU64"),
    },
    // MOV and MOVSX share a code; the offset selects, and the name carries it.
    NameCase {
        opcode: 0xbf,
        offset: 0,
        name: Some("MOV_X_ALU64"),
    },
    NameCase {
        opcode: 0xbf,
        offset: 16,
        name: Some("MOVSX16_X_ALU64"),
    },
    NameCase {
        opcode: 0xbf,
        offset: 32,
        name: Some("MOVSX32_X_ALU64"),
    },
    // The sign-extending moves of the 32-bit class.
    NameCase {
        opcode: 0xbc,
        offset: 8,
        name: Some("MOVSX8_X_ALU"),
    },
    NameCase {
        opcode: 0xbc,
        offset: 16,
        name: Some("MOVSX16_X_ALU"),
    },
    // A row outside the arithmetic classes.
    NameCase {
        opcode: 0x95,
        offset: 0,
        name: None,
    },
];

#[test]
fn test_name_cases() {
    let sources = Sources::open();
    let tables = Tables::read(&sources.document).unwrap();
    for case in NAME_CASES {
        let row = sources
            .registry
            .iter()
            .find(|row| row.opcode == case.opcode && row.offset == Constraint::Fixed(case.offset))
            .unwrap_or_else(|| panic!("no row at {:#04x}", case.opcode));
        assert_eq!(
            tables.encoding_name(row).unwrap().as_deref(),
            case.name,
            "{:#04x}",
            case.opcode
        );
    }
}

#[test]
fn test_derives_arithmetic_table() {
    let module = Sources::open().module();
    assert_eq!(module.word_width.bits(), 64);
    assert_eq!(module.entries.len(), 63);
}

#[test]
fn test_register_fields_carry_bound() {
    let bound = Primitive::bounded(4, 10);
    let module = Sources::open().module();
    for entry in &module.entries {
        for segment in entry.encoding.variable_named_segments() {
            let name = segment.name.as_deref().unwrap();
            let field = layout::FIELDS
                .iter()
                .find(|field| field.name == name)
                .unwrap();
            let expected = field.is_register().then(|| bound.clone());
            assert_eq!(segment.declared_ty, expected, "{}: {name}", entry.name);
        }
    }
    let register = Type::Struct(StructType {
        name: "Reg".to_string(),
        fields: vec![Field {
            name: "index".to_string(),
            ty: FieldType::Primitive(bound),
        }],
    });
    assert_eq!(module.types, vec![register]);
}

/// An entry with the bits it pins and the operands it takes.
struct EntryCase {
    name: &'static str,
    mask: u64,
    value: u64,
    ir: StructType,
}

fn reg(name: &str) -> Field {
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
            ir: ir("AddXAlu64", vec![reg("dst"), reg("src")]),
        },
        EntryCase {
            name: "ADD_K_ALU64",
            mask: 0x0000_0000_ffff_f0ff,
            value: 0x0000_0000_0000_0007,
            ir: ir("AddKAlu64", vec![reg("dst"), bits("imm", 32)]),
        },
        EntryCase {
            name: "NEG_K_ALU64",
            mask: 0xffff_ffff_ffff_f0ff,
            value: 0x0000_0000_0000_0087,
            ir: ir("NegKAlu64", vec![reg("dst")]),
        },
        EntryCase {
            name: "MOVSX8_X_ALU64",
            mask: 0xffff_ffff_ffff_00ff,
            value: 0x0000_0000_0008_00bf,
            ir: ir("Movsx8XAlu64", vec![reg("dst"), reg("src")]),
        },
        EntryCase {
            name: "SDIV_X_ALU",
            mask: 0xffff_ffff_ffff_00ff,
            value: 0x0000_0000_0001_003c,
            ir: ir("SdivXAlu", vec![reg("dst"), reg("src")]),
        },
    ]
}

#[test]
fn test_entry_cases() {
    let entries = Sources::open().module().entries;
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
