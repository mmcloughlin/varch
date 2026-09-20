use bpf_iana::{
    spec::{self, Constraint, Instruction},
    xml,
};

fn instructions() -> Vec<Instruction> {
    let path = std::env::var("BIASM_BPF_REGISTRY_PATH").expect("BIASM_BPF_REGISTRY_PATH");
    let registry = xml::read(path).expect("read registry");
    spec::instructions(&registry).expect("lift instructions")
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
    assert_eq!(jump.description, "goto +offset");
    assert_eq!(jump.groups, ["base32"]);
    assert_eq!(jump.reference.document, "rfc9669");
    assert_eq!(
        jump.reference.location,
        "RFC9669, Section 4.3 (Jump Instructions)"
    );
}
