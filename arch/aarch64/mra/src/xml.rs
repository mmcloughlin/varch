use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

use anyhow::Result;
use quick_xml::de::from_reader;
use serde::de::DeserializeOwned;

use crate::schema::{Alphaindex, Encodingindex, Instructionsection};

/// The file holding the pseudocode the instructions call into.
pub(crate) const SHARED_PSEUDOCODE_FILE: &str = "shared_pseudocode.xml";

#[derive(Debug)]
pub struct Spec {
    root: PathBuf,
}

impl Spec {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn encoding_index(&self) -> Result<Encodingindex> {
        self.parse_file("encodingindex.xml")
    }

    pub fn alpha_index<P: AsRef<Path>>(&self, path: P) -> Result<Alphaindex> {
        self.parse_file(path)
    }

    pub fn instruction_section<P: AsRef<Path>>(&self, path: P) -> Result<Instructionsection> {
        self.parse_file(path)
    }

    /// Parse instruction sections for all iforms.
    ///
    /// Note this is not the same as all files with document type
    /// `instructionsection`. In particular the the shared pseudocode library is
    /// not included in the returned list, which reuses the same
    /// instructionsection XML element but does not represent an instruction
    /// form.
    pub fn iform_instruction_sections(&self) -> Result<Vec<Instructionsection>> {
        let alpha_index_paths = [
            "index.xml",
            "fpsimdindex.xml",
            "sveindex.xml",
            "mortlachindex.xml",
        ];
        let mut instruction_sections = Vec::new();
        for path in &alpha_index_paths {
            let alpha_index = self.alpha_index(path)?;
            for iform in alpha_index.iforms.iform {
                let instruction_section = self.instruction_section(iform.iformfile)?;
                instruction_sections.push(instruction_section);
            }
        }
        Ok(instruction_sections)
    }

    /// Read the shared pseudocode library instruction section.
    pub fn shared_pseudocode(&self) -> Result<Instructionsection> {
        self.instruction_section(SHARED_PSEUDOCODE_FILE)
    }

    fn parse_file<T, P>(&self, path: P) -> Result<T>
    where
        P: AsRef<Path>,
        T: DeserializeOwned,
    {
        let path = self.root.join(path);
        let f = File::open(path)?;
        let r = BufReader::new(f);
        Ok(from_reader(r)?)
    }
}
