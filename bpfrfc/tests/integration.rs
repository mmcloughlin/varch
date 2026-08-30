use bpfrfc::{spec::Document, xml};

fn document() -> Document {
    let path = std::env::var("BIASM_BPF_RFC_PATH").expect("BIASM_BPF_RFC_PATH");
    let rfc = xml::read(path).expect("read rfc");
    Document::from_xml(&rfc).expect("collect tables")
}

#[test]
fn test_read_all_tables() {
    assert_eq!(document().tables().len(), 18);
}
