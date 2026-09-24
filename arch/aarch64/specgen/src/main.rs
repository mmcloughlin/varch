//! Generate the ISA specification from the MRA corpus.

use std::path::PathBuf;

use anyhow::{Context, Result};
use clap::Parser as ClapParser;

use aarch64_specgen::generator::Generator;

#[derive(ClapParser, Debug)]
#[command(version, about)]
struct Options {
    /// Root directory of the unpacked Arm MRA XML corpus.
    #[arg(long = "mra-path")]
    mra_path: PathBuf,
    /// The specification the module is written into.
    #[arg(long = "spec-dir", env = "BIASM_AARCH64_SPEC_DIR")]
    spec_dir: PathBuf,
}

fn main() -> Result<()> {
    let opts = Options::parse();
    let xml_spec = mra::xml::Spec::new(opts.mra_path);
    let spec = mra::spec::Spec::from_xml(&xml_spec).context("load MRA spec")?;

    let mut generator = Generator::new(&spec);
    generator.add_encoding("ADD_64_addsub_shift")?;
    generator.add_encoding("ADDS_64_addsub_shift")?;
    generator.add_encoding("AND_32_log_shift")?;
    generator.add_encoding("ADD_64_addsub_imm")?;
    generator.add_encoding("AND_64_log_imm")?;
    generator.add_encoding("AND_32_log_imm")?;
    generator.add_encoding("ADD_64_addsub_ext")?;
    generator.add_encoding("UMULH_64_dp_3src")?;
    generator.add_encoding("MADD_64A_dp_3src")?;
    generator.add_encoding("CSEL_64_condsel")?;
    generator.add_encoding("LDR_64_ldst_pos")?;
    generator.add_encoding("LDRB_32_ldst_pos")?;
    let specification = generator.build()?;
    isaspec::store::Store::new(opts.spec_dir).write(&specification)
}
