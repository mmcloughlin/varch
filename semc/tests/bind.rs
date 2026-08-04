//! Binding encodings against the real MRA data.

use std::collections::BTreeSet;
use std::path::PathBuf;

use mra::spec::{InstForm, InstFormSect, Spec};
use mra::xml;
use semc::bind::{self, Binding};

/// Encodings the architecture declares outside the alias pages.
const EXPECTED_ENCODINGS: usize = 4332;

/// Functions they bind into, which is one per instruction class.
const EXPECTED_FUNCTIONS: usize = 3312;

fn source() -> xml::Spec {
    xml::Spec::new(PathBuf::from(
        std::env::var("BIASM_ISA_DATA_PATH").expect("BIASM_ISA_DATA_PATH locates the MRA"),
    ))
}

/// Every binding the architecture declares.
fn architecture() -> Vec<Binding> {
    let spec = Spec::from_xml(&source()).expect("reading the architecture");
    bind::bindings(&spec).expect("binding the architecture")
}

/// One encoding's binding, read from the page it lives on.
fn binding(file: &str, encoding: &str) -> Binding {
    let section = source()
        .instruction_section(file)
        .unwrap_or_else(|err| panic!("reading {file}: {err:#}"));
    let page = InstFormSect::try_from(&section).unwrap_or_else(|err| panic!("{file}: {err:#}"));
    let InstForm::Instruction(instruction) = &page.form else {
        panic!("{file} describes an alias");
    };
    bind::page_bindings(&page, instruction)
        .unwrap_or_else(|err| panic!("{file}: {err:#}"))
        .into_iter()
        .find(|binding| binding.encoding == encoding)
        .unwrap_or_else(|| panic!("{file} does not declare {encoding}"))
}

#[test]
fn test_binds_every_encoding_once() {
    let bindings = architecture();
    assert_eq!(bindings.len(), EXPECTED_ENCODINGS);

    let encodings: BTreeSet<&str> = bindings.iter().map(|b| b.encoding.as_str()).collect();
    assert_eq!(encodings.len(), EXPECTED_ENCODINGS);

    let functions: BTreeSet<&str> = bindings.iter().map(|b| b.function.as_str()).collect();
    assert_eq!(functions.len(), EXPECTED_FUNCTIONS);
}

/// A binding's open fields are what its semantics takes as parameters, so no
/// two of them may go by one name.
#[test]
fn test_parameter_names_are_distinct_within_a_binding() {
    for binding in architecture() {
        let params = binding.params();
        let names: BTreeSet<&str> = params.iter().map(|field| field.name.as_str()).collect();
        assert_eq!(
            names.len(),
            params.len(),
            "{} binds two parameters to one name",
            binding.encoding
        );
    }
}

/// Calls read against their register diagrams by hand.
///
/// The two `ADCS` forms differ in one bit. `AND` immediate has a field the
/// 32-bit form fixes and the 64-bit form leaves open. `MOVK` fixes the top of
/// a field and `PRFM` fixes the middle of one. `TBZ` leaves a field open at
/// the top of the word, and `UDF` names one field and fixes the rest.
#[test]
fn test_expected_calls() {
    let expected = [
        (
            "adcs.xml",
            "ADCS_32_addsub_carry",
            "instr_adcs('0', '0', '1', Rm, Rn, Rd)",
        ),
        (
            "adcs.xml",
            "ADCS_64_addsub_carry",
            "instr_adcs('1', '0', '1', Rm, Rn, Rd)",
        ),
        (
            "and_log_imm.xml",
            "AND_32_log_imm",
            "instr_and_log_imm('0', '00', '0', immr, imms, Rn, Rd)",
        ),
        (
            "and_log_imm.xml",
            "AND_64_log_imm",
            "instr_and_log_imm('1', '00', N, immr, imms, Rn, Rd)",
        ),
        (
            "movk.xml",
            "MOVK_32_movewide",
            "instr_movk('0', '11', ('0' :: hw_0), imm16, Rd)",
        ),
        (
            "prfm_reg.xml",
            "PRFM_P_ldst_regoff",
            "instr_prfm_reg('11', '0', '10', Rm, (option_2 :: '1' :: option_0), S, Rn, Rt)",
        ),
        (
            "tbz.xml",
            "TBZ_only_testbranch",
            "instr_tbz(b5, '0', b40, imm14, Rt)",
        ),
        (
            "udf_perm_undef.xml",
            "UDF_only_perm_undef",
            "instr_udf_perm_undef(imm16)",
        ),
    ];
    for (file, encoding, call) in expected {
        assert_eq!(
            binding(file, encoding).to_string(),
            format!("{encoding} {call}")
        );
    }
}

#[test]
fn test_the_params_are_the_open_fields() {
    let expected = [
        (
            "adcs.xml",
            "ADCS_32_addsub_carry",
            vec![("Rm", 5u32), ("Rn", 5), ("Rd", 5)],
        ),
        (
            "movk.xml",
            "MOVK_32_movewide",
            vec![("hw_0", 1), ("imm16", 16), ("Rd", 5)],
        ),
        (
            "udf_perm_undef.xml",
            "UDF_only_perm_undef",
            vec![("imm16", 16)],
        ),
    ];
    for (file, encoding, fields) in expected {
        let params = binding(file, encoding).params();
        let got: Vec<(&str, u32)> = params
            .iter()
            .map(|field| (field.name.as_str(), field.ty.width().expect("a bitvector")))
            .collect();
        assert_eq!(got, fields, "{encoding}");
    }
}
