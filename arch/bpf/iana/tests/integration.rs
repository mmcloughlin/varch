use bpf_iana::{
    schema::Registry,
    spec::{self, Constraint, Description, Instruction},
    xml,
};
use bpf_notation::{Field, Stmt};

fn registry() -> Registry {
    let path = std::env::var("BIASM_BPF_REGISTRY_PATH").expect("BIASM_BPF_REGISTRY_PATH");
    xml::read(path).expect("read registry")
}

fn instructions() -> Vec<Instruction> {
    spec::instructions(&registry()).expect("lift instructions")
}

#[test]
fn test_read_all_instructions() {
    assert_eq!(instructions().len(), 168);
}

#[test]
fn test_check_one_opcode() {
    let instructions = instructions();
    let jump = instructions
        .iter()
        .find(|instruction| instruction.opcode == 0x05)
        .expect("opcode 0x05");
    assert_eq!(jump.src_reg, Constraint::Fixed(0));
    assert_eq!(jump.offset, Constraint::Any);
    assert_eq!(jump.imm, Constraint::Fixed(0));
    assert_eq!(
        jump.description,
        Description::Statement(Stmt::Goto(Field::Offset))
    );
    assert_eq!(jump.groups, ["base32"]);
    assert_eq!(jump.reference.document, "rfc9669");
    assert_eq!(
        jump.reference.location,
        "RFC9669, Section 4.3 (Jump Instructions)"
    );
}

#[test]
fn test_counts_notes() {
    let notes = instructions()
        .iter()
        .filter(|instruction| matches!(instruction.description, Description::Note(_)))
        .count();
    assert_eq!(notes, 9);
}

/// Each description prints back to the registry's text up to spacing, and
/// parses back from its printed form to itself.
#[test]
fn test_round_trips_descriptions() {
    let registry = registry();
    let instructions = spec::instructions(&registry).expect("lift instructions");
    let records = &spec::instruction_set(&registry)
        .expect("instruction set")
        .record;
    assert_eq!(records.len(), instructions.len());

    for (record, instruction) in records.iter().zip(&instructions) {
        let text = &record.description.char_data;
        let printed = instruction.description.to_string();
        assert_eq!(unspaced(&printed), unspaced(text), "{text:?}");
        let reparsed: Description = printed.parse().expect("parse printed description");
        assert_eq!(reparsed, instruction.description, "{text:?}");
    }
}

/// The text with its spacing removed, since the registry spaces some
/// descriptions unevenly: `(u32) imm` beside `(u32)dst`.
fn unspaced(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}
