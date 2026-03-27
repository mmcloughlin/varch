use anyhow::Result;

use mra_meta::schema::{mra_codegen_options, mra_xml_files};
use xmlschema::generate::generate_schema;

fn main() -> Result<()> {
    env_logger::init();
    let xml_files = mra_xml_files()?;
    let options = mra_codegen_options();
    let src = generate_schema(&xml_files, &options)?;
    print!("{src}");
    Ok(())
}
