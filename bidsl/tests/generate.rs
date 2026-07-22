//! Code generation of the multi-field call wiring.

use bidsl::bi::Origin;
use bidsl::generate::{CodegenOptions, Generator};
use bidsl::parse::Parser;

/// Generate Rust from a .bi source string with default options.
fn generate(src: &str) -> String {
    let file = Parser::new().parse(src, Origin::Unknown).unwrap();
    let mut out = String::new();
    Generator::new(&mut out)
        .with_options(CodegenOptions::default())
        .generate_file(&file)
        .unwrap();
    out
}

/// A multi-field call binds a group of fields to one field on the other
/// side: the forward leg destructures the call's tuple result, and the
/// backward leg passes the fields back as a tuple argument.
#[test]
fn multi_field_call_wires_a_tuple() {
    let src = "\
struct HintImm { imm: bits(7), }
struct EncHint { crm: bits(4), op2: bits(3), }

mapping demo (a: HintImm) <-> (b: EncHint) {
    a <-> HintImm { imm };
    imm <-> encdec_hint_imm() <-> (crm, op2);
    EncHint { crm, op2 } <-> b;
}
";
    let out = generate(src);
    // Forward: the tuple result binds crm and op2.
    assert!(
        out.contains("let (crm, op2) = encdec_hint_imm_fwd(imm)?;"),
        "{out}"
    );
    assert!(out.contains("Some((crm, op2)) =>"), "{out}");
    // Backward: crm and op2 feed the call as a tuple argument.
    assert!(
        out.contains("let imm = encdec_hint_imm_back((crm, op2))?;"),
        "{out}"
    );
    assert!(
        out.contains("match spec_encdec_hint_imm_back((crm, op2)) {"),
        "{out}"
    );
}
