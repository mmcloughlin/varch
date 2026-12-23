//! Test parsing the assembly templates in the MRA.

use std::collections::BTreeMap;
use std::path::PathBuf;

use aarch64_specgen::asmtemplate;
use aarch64_specgen::support::{Error, Shape};
use mra::spec::{Encoding, Spec};
use mra::xml;

/// The architecture the build downloaded.
fn spec() -> Spec {
    Spec::from_xml(&xml::Spec::new(path_from_env("VARCH_ISA_DATA_PATH")))
        .unwrap_or_else(|err| panic!("{err:#}"))
}

/// The path an environment variable names.
fn path_from_env(name: &str) -> PathBuf {
    PathBuf::from(
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run the build pipeline")),
    )
}

/// Every encoding in the release.
fn encodings(spec: &Spec) -> Vec<&Encoding> {
    let mut encodings = Vec::new();
    for page in &spec.inst_form_sects {
        for class in page.form.classes() {
            encodings.extend(&class.encodings);
        }
    }
    encodings
}

/// Test the parse-print round trip over every assembly template in the MRA.
///
/// Validates that every template that parses prints back exactly as the MRA
/// writes it. Some shapes are explicitly unsupported, and we confirm the
/// expected counts of them. Any other error fails the test.
#[test]
fn test_round_trips() {
    let spec = spec();
    let mut parsed = 0;
    let mut shapes: BTreeMap<Shape, usize> = BTreeMap::new();
    for encoding in encodings(&spec) {
        let template = &encoding.asmtemplate;
        match asmtemplate::parse(template) {
            Ok(parse) => {
                assert_eq!(parse.to_string(), template.to_string(), "{}", encoding.name);
                parsed += 1;
            }
            Err(Error::Unsupported(unsupported)) => {
                *shapes.entry(unsupported.shape).or_default() += 1;
            }
            Err(Error::Failed(error)) => panic!("{}: {error:?}", encoding.name),
        }
    }

    assert_eq!(parsed, 4622);
    let expected = BTreeMap::from([(Shape::BracedChoice, 1)]);
    assert_eq!(shapes, expected);
}

/// An encoding and its expected parse.
struct TemplateCase {
    /// Encoding name.
    name: &'static str,
    /// Expected parse in EBNF-like debug representation.
    parse: &'static str,
}

fn template_cases() -> Vec<TemplateCase> {
    vec![
        // An optional group inside another.
        TemplateCase {
            name: "ADD_64_addsub_ext",
            parse: r##""ADD  " <Xd|SP> ", " <Xn|SP> ", " <R> <m> [", " <extend> " " ["#" <amount>]]"##,
        },
        // A register list, with braces kept as text.
        TemplateCase {
            name: "LD1_asisdlse_R1_1v",
            parse: r#""LD1  { " <Vt> "." <T> " }, [" <Xn|SP> "]""#,
        },
        // An optional group inside a register list.
        TemplateCase {
            name: "zero_za_i_",
            parse: r#""ZERO  { " [<mask>] " }""#,
        },
        // Two alternations, and an optional group inside another.
        TemplateCase {
            name: "PRFM_P_ldst_regoff",
            parse: r##""PRFM  " (<prfop> | "#" <imm5>) ", [" <Xn|SP> ", " (<Wm> | <Xm>) [", " <extend> " " [<amount>]] "]""##,
        },
    ]
}

#[test]
fn test_template_cases() {
    let spec = spec();
    let encodings = encodings(&spec);
    for case in template_cases() {
        let parse = parse_named(&encodings, case.name);
        assert_eq!(format!("{parse:?}"), case.parse, "{}", case.name);
    }
}

/// Template cases for testing optional groups with spaces.
fn spaced_cases() -> Vec<TemplateCase> {
    vec![
        // The spaces after the mnemonic, before a group.
        TemplateCase {
            name: "RET_64R_branch_reg",
            parse: r#""RET" [" " <Xn>]"#,
        },
        // A space of its own, before a group inside another.
        TemplateCase {
            name: "ADD_64_addsub_ext",
            parse: r##""ADD  " <Xd|SP> ", " <Xn|SP> ", " <R> <m> [", " <extend> [" " "#" <amount>]]"##,
        },
    ]
}

#[test]
fn test_spaces_in_groups() {
    let spec = spec();
    let encodings = encodings(&spec);
    for case in spaced_cases() {
        let parse = parse_named(&encodings, case.name);
        assert_eq!(
            format!("{:?}", parse.with_spaces_in_groups()),
            case.parse,
            "{}",
            case.name
        );
    }
}

/// The parse of the named encoding's template.
fn parse_named<'s>(encodings: &[&'s Encoding], name: &str) -> asmtemplate::Template<'s> {
    let encoding = encodings
        .iter()
        .find(|encoding| encoding.name == name)
        .unwrap_or_else(|| panic!("no encoding named {name}"));
    asmtemplate::parse(&encoding.asmtemplate).unwrap_or_else(|error| panic!("{name}: {error:?}"))
}
