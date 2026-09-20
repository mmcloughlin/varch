use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    str,
};

use anyhow::{Result, bail};
use quick_xml::{Reader, de::from_str, events::Event};

use mra::{
    encodedin::EncodedIn,
    schema::{Alphaindex, ConstraintTextMappings, Encodingindex, Instructionsection, Textsection},
    spec, xml,
};

fn mra_root() -> Result<PathBuf> {
    let path = std::env::var("BIASM_ISA_DATA_PATH")?;
    Ok(PathBuf::from(path))
}

fn mra_xml_files() -> Result<Vec<PathBuf>> {
    let root = mra_root()?;
    let mut xml_files = Vec::new();
    for entry in root.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        if let Some(ext) = path.extension()
            && ext == "xml"
        {
            xml_files.push(path);
        }
    }
    xml_files.sort();
    Ok(xml_files)
}

fn read_xml_doctype<P: AsRef<Path>>(path: P) -> Result<String> {
    let mut reader = Reader::from_file(path)?;
    let mut buf = Vec::new();
    loop {
        let event = reader.read_event_into(&mut buf)?;
        match event {
            Event::DocType(text) => return Ok(str::from_utf8(&text)?.to_string()),
            Event::Eof => bail!("no DOCTYPE found"),
            _ => {}
        }
    }
}

fn doctype_name(doctype: &str) -> Option<&str> {
    doctype.split_whitespace().next()
}

#[test]
fn test_parse_all_xml() {
    let xml_files = mra_xml_files().unwrap();
    assert!(!xml_files.is_empty());
    for xml_file in xml_files {
        println!("parsing: {:?}", xml_file.file_name().unwrap());

        // Read input XML.
        let input = std::fs::read_to_string(&xml_file).unwrap();

        // Determine doctype, and therefore the type to deserialize into.
        let doctype = read_xml_doctype(&xml_file).unwrap();
        let doctype_name = doctype_name(&doctype).unwrap();

        // Parse
        match doctype_name {
            "instructionsection" => {
                let _: Instructionsection = from_str(&input).unwrap();
            }
            "constraint_text_mappings" => {
                let _: ConstraintTextMappings = from_str(&input).unwrap();
            }
            "encodingindex" => {
                let _: Encodingindex = from_str(&input).unwrap();
            }
            "alphaindex" => {
                let _: Alphaindex = from_str(&input).unwrap();
            }
            "textsection" => {
                let _: Textsection = from_str(&input).unwrap();
            }
            _ => panic!("unhandled DOCTYPE: {doctype_name}"),
        }
    }
}

#[test]
fn test_parses_all_instruction_sections() {
    // Expected doctype for instruction sections for iforms.
    //
    // Note that the full doctype is needed, because we also see shared
    // pseudocode with doctype name "instructionsection":
    //
    //  <!DOCTYPE instructionsection PUBLIC "-//ARM//DTD instructionsection //EN" "sharedps.dtd">
    //
    // The "textsection" type shares the "iform-p.dtd" DTD file.
    //
    //  <!DOCTYPE textsection PUBLIC "-//ARM//DTD textsection //EN" "iform-p.dtd">
    const INSTRUCTION_SECTION_IFORM_DOCTYPE: &str =
        "instructionsection  PUBLIC '-//ARM//DTD instructionsection //EN'  'iform-p.dtd'";

    // Parse using Spec API.
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);
    let instruction_sections = xml_spec.iform_instruction_sections().unwrap();

    // Count files by doctype.
    let xml_files = mra_xml_files().unwrap();
    let mut doctype_count = HashMap::<String, usize>::new();
    for xml_file in xml_files {
        let doctype = read_xml_doctype(&xml_file).unwrap();
        let count = doctype_count.entry(doctype).or_default();
        *count += 1;
    }

    println!("doctype_count: {doctype_count:?}");

    // Expect that we should have parsed all files with the expected doctype.
    assert_eq!(
        instruction_sections.len(),
        doctype_count[INSTRUCTION_SECTION_IFORM_DOCTYPE]
    );
}

#[test]
fn test_shared_pseudocode() {
    // Read shared pseudocode.
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);
    let shared_pseudocode = xml_spec.shared_pseudocode().unwrap();

    // Confirm it contains pseudocode sections.
    assert_eq!(shared_pseudocode.ty, "pseudocode");
    assert!(!shared_pseudocode.ps_section.is_empty());
    for ps_section in &shared_pseudocode.ps_section {
        assert!(ps_section.howmany > 0);
        assert_eq!(ps_section.howmany, ps_section.ps.len().try_into().unwrap());
    }
}

#[test]
fn test_spec_from_xml() {
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);
    let spec = spec::Spec::from_xml(&xml_spec).unwrap();
    assert!(!spec.inst_form_sects.is_empty());
    assert!(!spec.class_sects.is_empty());
}

/// Sort every page into a form.
///
/// Conversion bails on a pseudocode section that is missing, duplicated,
/// or of an unexpected kind, so passing the corpus through it checks the
/// structure as well as the counts.
#[test]
fn test_page_forms() {
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);
    let spec = spec::Spec::from_xml(&xml_spec).unwrap();

    let (instructions, aliases): (Vec<_>, Vec<_>) = spec
        .inst_form_sects
        .iter()
        .partition(|ifs| ifs.form.as_instruction().is_some());
    assert_eq!(instructions.len(), 2121);
    assert_eq!(aliases.len(), 170);
}

/// Lift every piece of pseudocode in the corpus.
///
/// The conversion bails on a link it cannot resolve, so covering the
/// shared library matters: it holds most of the links, and all of the
/// definition anchors.
#[test]
fn test_pseudocode_lifts() {
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);

    let mut sections = xml_spec.iform_instruction_sections().unwrap();
    sections.push(xml_spec.shared_pseudocode().unwrap());

    let mut pieces = 0;
    for section in &sections {
        let classes = section.classes.iter().flat_map(|c| &c.iclass);
        let class_sections = classes.filter_map(|iclass| iclass.ps_section.as_ref());
        for ps_section in section.ps_section.iter().chain(class_sections) {
            for ps in &ps_section.ps {
                let code = spec::Pseudocode::try_from(&ps.pstext).unwrap();
                assert!(!code.text().trim().is_empty());
                pieces += 1;
            }
        }
    }

    assert_eq!(pieces, 7349);
}

/// Check parse print round-trip for every `encodedin` attribute.
#[test]
fn test_encodedin_round_trips() {
    let root = mra_root().unwrap();
    let xml_spec = xml::Spec::new(root);

    let mut attributes = 0;
    for section in xml_spec.iform_instruction_sections().unwrap() {
        let explanations = section.explanations.iter().flat_map(|e| &e.explanation);
        for explanation in explanations {
            let accounts = explanation.account.iter().map(|a| a.encodedin.as_str());
            let definitions = explanation.definition.iter().map(|d| d.encodedin.as_str());
            for source in accounts.chain(definitions).filter(|s| !s.is_empty()) {
                let encodedin: EncodedIn = source.parse().unwrap();
                assert_eq!(encodedin.to_string(), source);
                attributes += 1;
            }
        }
    }

    assert_eq!(attributes, 11682);
}
