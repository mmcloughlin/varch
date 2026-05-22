//! Assemble a bidsl program from an isaspec source tree.

use anyhow::Result;
use bidsl::bi::Program;
use bidsl::parse::Parser;
use isaspec::Sources;

use crate::synthesize::synthesize_types;

/// Assemble a [`Program`] from `sources`.
///
/// Reads every `.bi` file in `sources.mappings_dir()`, parses each as
/// a [`bidsl::bi::File`], prepends a synthetic file carrying type
/// declarations derived from the spec [`isaspec::Module`], and
/// returns the aggregated [`Program`].
pub fn generate(sources: &Sources) -> Result<Program> {
    let module = sources.module()?;
    let parser = Parser::new();
    let mut files = vec![synthesize_types(&module)];
    for path in sources.mapping_paths()? {
        files.push(parser.parse_file(&path)?);
    }
    Ok(Program { files })
}
