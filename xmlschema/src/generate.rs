use std::path::Path;

use anyhow::Result;

use crate::{
    codegen::{self, CodegenOptions},
    parser::Parser,
    schema::Schema,
};

pub fn generate_schema<P: AsRef<Path>>(inputs: &[P], options: &CodegenOptions) -> Result<String> {
    let mut parser = Parser::new();
    for input in inputs {
        log::debug!("parsing: {}", input.as_ref().display());
        parser.parse_file(input)?;
    }
    log::info!("parsed {} files", inputs.len());

    // Report profile.
    let profile = parser.profile();

    // Derive schema.
    let schema = Schema::from_profile(profile)?;

    // Generate.
    codegen::codegen(&schema, options)
}
