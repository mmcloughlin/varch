//! Shared access to the registry and the document.

use std::path::PathBuf;

use bpfiana::spec::Instruction;
use bpfrfc::spec::Document;

/// The two published sources an entry is derived from.
pub(crate) struct Sources {
    pub(crate) registry: Vec<Instruction>,
    pub(crate) document: Document,
}

impl Sources {
    /// Opens the pinned registry and RFC the build downloaded.
    pub(crate) fn open() -> Sources {
        let registry = bpfiana::xml::read(path_from_env("BIASM_BPF_REGISTRY_PATH"))
            .unwrap_or_else(|err| panic!("{err:#}"));
        let rfc = bpfrfc::xml::read(path_from_env("BIASM_BPF_RFC_XML_PATH"))
            .unwrap_or_else(|err| panic!("{err:#}"));
        Sources {
            registry: bpfiana::spec::instructions(&registry)
                .unwrap_or_else(|err| panic!("{err:#}")),
            document: Document::from_xml(&rfc).unwrap_or_else(|err| panic!("{err:#}")),
        }
    }
}

/// The path an environment variable names.
fn path_from_env(name: &str) -> PathBuf {
    PathBuf::from(
        std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set; run the build pipeline")),
    )
}
