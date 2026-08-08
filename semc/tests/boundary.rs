//! The boundary table against the whole architecture's export.

use std::path::PathBuf;

use asl::program::Program;
use semc::boundary::{Policy, PolicyTable, Primitive};

fn export_path() -> PathBuf {
    let path = std::env::var("BIASM_ASL_EXPORT_PATH")
        .expect("BIASM_ASL_EXPORT_PATH points at the export; run the build pipeline");
    let path = PathBuf::from(path);
    assert!(
        path.is_file(),
        "the export is missing at {}; run the build pipeline",
        path.display()
    );
    path
}

/// Run a test body on a thread with room for the deepest declaration.
fn on_a_deep_stack(body: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(32 << 20)
        .spawn(body)
        .expect("spawning the test thread")
        .join()
        .unwrap_or_else(|payload| std::panic::resume_unwind(payload));
}

// Building the table is what checks every name in it against the architecture,
// so the spot classifications below stand on a table the export agrees with.
#[test]
fn test_checks_the_architecture() {
    on_a_deep_stack(|| {
        let path = export_path();
        let program = Program::open(&path).unwrap_or_else(|err| panic!("{err:#}"));
        let table = PolicyTable::checked(&program).unwrap_or_else(|err| panic!("{err:#}"));

        assert_eq!(table.policy("X"), Policy::Boundary);
        assert_eq!(table.policy("Undefined"), Policy::Boundary);
        assert_eq!(table.policy("UInt"), Policy::Primitive(Primitive::UInt));
        assert_eq!(table.policy("AddWithCarry"), Policy::Inline);
    });
}
