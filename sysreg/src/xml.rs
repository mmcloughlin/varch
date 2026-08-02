use std::{
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    str,
};

use anyhow::{Context, Result, bail};
use quick_xml::{Reader, de::from_reader, events::Event};
use serde::de::DeserializeOwned;
use strum::EnumString;

use crate::schema::{RegisterIndex, RegisterPage};

/// Document type declared by a file in the release.
///
/// Variant names follow the document type declaration, except where Arm
/// writes one as a single word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumString)]
#[strum(serialize_all = "snake_case")]
pub enum DocType {
    AccessInstructionDefs,
    ArchitectureInfo,
    RegisterBlockPage,
    RegisterIndex,
    RegisterPage,
    #[strum(serialize = "sysregindex")]
    SysRegIndex,
    #[strum(serialize = "textsection")]
    TextSection,
}

/// An XML file in the release, and the document type it declares.
#[derive(Debug, Clone)]
pub struct Document {
    pub path: PathBuf,
    pub doctype: DocType,
}

/// An unpacked Arm system register XML release.
#[derive(Debug)]
pub struct Spec {
    root: PathBuf,
}

impl Spec {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Read every XML file in the release, with the type it declares.
    ///
    /// The release has no index of its own contents, so the document type
    /// declaration is the only structure available to sort files by.
    pub fn documents(&self) -> Result<Vec<Document>> {
        let mut documents = Vec::new();
        for entry in self
            .root
            .read_dir()
            .with_context(|| format!("failed to read {}", self.root.display()))?
        {
            let path = entry?.path();
            if path.extension().is_none_or(|ext| ext != "xml") {
                continue;
            }
            let doctype = read_doctype(&path)?;
            documents.push(Document { path, doctype });
        }
        documents.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(documents)
    }

    /// Read the page for every register the indexes link to.
    pub fn register_pages(&self) -> Result<Vec<RegisterPage>> {
        let mut pages = Vec::new();
        for document in self.documents()? {
            if document.doctype != DocType::RegisterIndex {
                continue;
            }
            let index: RegisterIndex = parse_file(&document.path)?;
            for link in &index.register_links.register_link {
                // Register links also appear inline in prose, where they carry
                // no file, so the schema makes the attribute optional. Within
                // an index it is always present.
                let register_path = link.registerfile.as_ref().with_context(|| {
                    format!(
                        "{}: register link {} has no file",
                        document.path.display(),
                        link.id
                    )
                })?;
                pages.push(parse_file(self.root.join(register_path))?);
            }
        }
        Ok(pages)
    }
}

/// Read an XML file and deserialize it into a schema type.
fn parse_file<T, P>(path: P) -> Result<T>
where
    P: AsRef<Path>,
    T: DeserializeOwned,
{
    let path = path.as_ref();
    let f = File::open(path).with_context(|| format!("failed to open {}", path.display()))?;
    let r = BufReader::new(f);
    from_reader(r).with_context(|| format!("failed to parse {}", path.display()))
}

/// Read the document type an XML file declares.
fn read_doctype<P: AsRef<Path>>(path: P) -> Result<DocType> {
    let path = path.as_ref();
    let mut reader =
        Reader::from_file(path).with_context(|| format!("failed to open {}", path.display()))?;
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf)? {
            Event::DocType(text) => {
                let declaration = str::from_utf8(&text)?;
                let name = declaration
                    .split_whitespace()
                    .next()
                    .with_context(|| format!("{}: empty DOCTYPE", path.display()))?;
                return name
                    .parse()
                    .with_context(|| format!("{}: unknown document type: {name}", path.display()));
            }
            Event::Eof => bail!("{}: no DOCTYPE found", path.display()),
            _ => {}
        }
    }
}
