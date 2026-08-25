//! The emitter against the whole architecture's export.

use asl::program::Program;
use semc::emit::library::Library;

mod common;

use common::{asl_export_path, on_a_deep_stack};

// Building the library is what checks its storage elements against the
// architecture, so the spot checks below stand on rows the export agrees with.
#[test]
fn test_checks_architecture() {
    on_a_deep_stack(|| {
        let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
        let library = Library::checked(&program).unwrap_or_else(|err| panic!("{err:#}"));

        let negative = library.element("PSTATE", Some("N")).expect("a flag");
        assert_eq!(negative.path(), ["pstate", "n"]);
        assert_eq!(negative.width, 1);
        let counter = library.element("_PC", None).expect("the counter");
        assert_eq!(counter.path(), ["pc"]);
        assert_eq!(counter.width, 64);
        // Process state the machine does not model has no row.
        assert_eq!(library.element("PSTATE", Some("EL")), None);
        assert_eq!(library.element("PSTATE", None), None);
    });
}
