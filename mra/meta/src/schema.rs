use std::path::PathBuf;

use anyhow::Result;

use xmlschema::codegen::CodegenOptions;

use crate::mra_root;

pub fn mra_xml_files() -> Result<Vec<PathBuf>> {
    let root = mra_root()?;
    let mut xml_files = Vec::new();
    for entry in root.read_dir()? {
        let entry = entry?;
        let path = entry.path();
        if let Some(ext) = path.extension() {
            if ext == "xml" {
                xml_files.push(path);
            }
        }
    }

    xml_files.sort();

    Ok(xml_files)
}

pub fn mra_codegen_options() -> CodegenOptions {
    let mut options = CodegenOptions::new();
    options.rustfmt = true;
    options.rename("type", "ty");
    options.rename("box", "bit_field");
    options
}
