use bpf_iana::spec::Description;
use bpf_rfc::{
    spec::{Constraint, Document},
    xml,
};

fn document() -> Document {
    let path = std::env::var("BIASM_BPF_RFC_XML_PATH").expect("BIASM_BPF_RFC_XML_PATH");
    let rfc = xml::read(path).expect("read rfc");
    Document::from_xml(&rfc).expect("collect tables")
}

fn registry() -> Vec<bpf_iana::spec::Instruction> {
    let path = std::env::var("BIASM_BPF_REGISTRY_PATH").expect("BIASM_BPF_REGISTRY_PATH");
    let registry = bpf_iana::xml::read(path).expect("read registry");
    bpf_iana::spec::instructions(&registry).expect("lift instructions")
}

fn constraint_from_registry(constraint: bpf_iana::spec::Constraint) -> Constraint {
    match constraint {
        bpf_iana::spec::Constraint::Any => Constraint::Any,
        bpf_iana::spec::Constraint::Fixed(value) => Constraint::Fixed(value),
    }
}

#[test]
fn test_read_all_tables() {
    let document = document();
    assert_eq!(document.tables().len(), 18);
    assert_eq!(document.classes().expect("classes").len(), 8);
    assert_eq!(document.sources().expect("sources").len(), 2);
    assert_eq!(document.arithmetic().expect("arithmetic").len(), 17);
    assert_eq!(document.jumps().expect("jumps").len(), 17);
    assert_eq!(document.modes().expect("modes").len(), 6);
    assert_eq!(document.sizes().expect("sizes").len(), 4);
    assert_eq!(
        document.initial_instructions().expect("appendix").len(),
        168
    );
}

#[test]
fn test_read_class() {
    let classes = document().classes().expect("classes");
    let alu64 = classes.iter().find(|c| c.name == "ALU64").expect("ALU64");
    assert_eq!(alu64.value, 0x7);
    assert_eq!(alu64.description, "64-bit arithmetic operations");
}

#[test]
fn test_read_source() {
    let sources = document().sources().expect("sources");
    let register = sources.iter().find(|s| s.name == "X").expect("X");
    assert_eq!(register.value, 1);
    assert_eq!(
        register.description,
        "use 'src_reg' register value as source operand"
    );
}

#[test]
fn test_read_arithmetic() {
    let arithmetic = document().arithmetic().expect("arithmetic");

    // MOVSX shares its code with MOV and the offset tells the two apart. It
    // is the only row offering more than one offset.
    let movsx = arithmetic
        .iter()
        .find(|op| op.name == "MOVSX")
        .expect("MOVSX");
    assert_eq!(movsx.code, 0xb);
    assert_eq!(movsx.offsets, [8, 16, 32]);
    assert_eq!(movsx.description, "dst = (s8,s16,s32)src");

    // END's description embeds a cross-reference.
    let end = arithmetic.iter().find(|op| op.name == "END").expect("END");
    assert_eq!(end.description, "byte swap operations (see Section 4.2)");
}

#[test]
fn test_read_jump() {
    let jumps = document().jumps().expect("jumps");

    // JEQ constrains no source register. It is one of three rows leaving the
    // notes cell empty.
    let jeq = jumps.iter().find(|op| op.name == "JEQ").expect("JEQ");
    assert_eq!(jeq.code, 0x1);
    assert_eq!(jeq.src_reg, Constraint::Any);
    assert_eq!(jeq.description, "PC += offset if dst == src");
    assert_eq!(jeq.notes, "");
}

#[test]
fn test_read_mode() {
    let modes = document().modes().expect("modes");
    let mem = modes.iter().find(|m| m.name == "MEM").expect("MEM");
    assert_eq!(mem.value, 3);
    assert_eq!(mem.description, "regular load and store operations");
}

#[test]
fn test_read_size() {
    let sizes = document().sizes().expect("sizes");
    let dw = sizes.iter().find(|s| s.name == "DW").expect("DW");
    assert_eq!(dw.value, 3);
    assert_eq!(dw.description, "double word (8 bytes)");
}

#[test]
fn test_appendix_matches_registry() {
    let published = document().initial_instructions().expect("appendix");
    let registered = registry();
    assert_eq!(published.len(), registered.len());

    // The citation column is left out: the registry names the section it
    // points at where the RFC only numbers it.
    for (index, (published, registered)) in published.iter().zip(&registered).enumerate() {
        assert_eq!(published.opcode, registered.opcode, "row {index}");
        assert_eq!(
            published.src_reg,
            constraint_from_registry(registered.src_reg),
            "row {index}"
        );
        assert_eq!(
            published.offset,
            constraint_from_registry(registered.offset),
            "row {index}"
        );
        assert_eq!(
            published.imm,
            constraint_from_registry(registered.imm),
            "row {index}"
        );
        let description: Description = published
            .description
            .parse()
            .expect("parse published description");
        assert_eq!(description, registered.description, "row {index}");
        assert_eq!(published.groups, registered.groups, "row {index}");
    }
}
