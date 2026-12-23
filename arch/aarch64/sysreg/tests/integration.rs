use std::path::PathBuf;

use quick_xml::de::from_str;

use sysreg::{
    schema::{
        AccessInstructionDefs, ArchitectureInfo, RegisterBlockPage, RegisterIndex, RegisterPage,
        Sysregindex, Textsection,
    },
    xml::{DocType, Spec},
};

fn spec() -> Spec {
    let root = std::env::var("VARCH_SYSREG_DATA_PATH").unwrap();
    Spec::new(PathBuf::from(root))
}

#[test]
fn test_parse_all_xml() {
    let spec = spec();
    let documents = spec.documents().unwrap();
    assert!(!documents.is_empty());

    for document in documents {
        println!("parsing: {}", document.path.display());
        let input = std::fs::read_to_string(&document.path).unwrap();

        // Deserialize into the type the document declares. The match is
        // exhaustive, so a document type the release adds has to be handled
        // here as well as in the loader.
        match document.doctype {
            DocType::AccessInstructionDefs => {
                let _: AccessInstructionDefs = from_str(&input).unwrap();
            }
            DocType::ArchitectureInfo => {
                let _: ArchitectureInfo = from_str(&input).unwrap();
            }
            DocType::RegisterBlockPage => {
                let _: RegisterBlockPage = from_str(&input).unwrap();
            }
            DocType::RegisterIndex => {
                let _: RegisterIndex = from_str(&input).unwrap();
            }
            DocType::RegisterPage => {
                let _: RegisterPage = from_str(&input).unwrap();
            }
            DocType::SysRegIndex => {
                let _: Sysregindex = from_str(&input).unwrap();
            }
            DocType::TextSection => {
                let _: Textsection = from_str(&input).unwrap();
            }
        }
    }
}

#[test]
fn test_register_pages() {
    let spec = spec();
    let register_pages = spec.register_pages().unwrap();

    // Expect the indexes to reach every register page in the release.
    let pages = spec
        .documents()
        .unwrap()
        .iter()
        .filter(|document| document.doctype == DocType::RegisterPage)
        .count();
    assert_eq!(register_pages.len(), pages);
}
