#[cfg(feature = "capstone")]
fn disassembles_add<D: extasm::Disassembler>(d: &D) {
    let text = d.disassemble(0x8b430441).unwrap();
    assert_eq!(text, "add x1, x2, x3, lsr #1");
}

#[cfg(feature = "capstone")]
#[test]
fn capstone() {
    disassembles_add(&extasm::capstone::Capstone::new().unwrap());
}
