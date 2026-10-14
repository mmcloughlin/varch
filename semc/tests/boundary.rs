//! The boundary table against the whole architecture's export.

use asl::program::Program;
use semc::boundary::{Policy, PolicyTable, Primitive, Split};

mod common;

use common::{asl_export_path, on_a_deep_stack};

// Building the table is what checks every name in it against the architecture,
// so the spot classifications below stand on a table the export agrees with.
#[test]
fn test_checks_architecture() {
    on_a_deep_stack(|| {
        let path = asl_export_path();
        let program = Program::open(&path).unwrap_or_else(|err| panic!("{err:#}"));
        let table = PolicyTable::checked(&program).unwrap_or_else(|err| panic!("{err:#}"));

        assert_eq!(table.policy("X"), Policy::Boundary);
        assert_eq!(table.policy("Undefined"), Policy::Undefined);
        assert_eq!(table.policy("UInt"), Policy::Primitive(Primitive::UInt));
        assert_eq!(
            table.policy("ExtendReg"),
            Policy::Split(Split {
                argument: "exttype"
            })
        );
        assert_eq!(table.policy("AddWithCarry"), Policy::Inline);
    });
}
