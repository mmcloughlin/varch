//! Register operands.
use paste::paste;
use vstd::prelude::*;

use crate::types::Reg;
use prim::U8Max;

/// Name register `idx` as `R<idx>` in exec code and `spec_r<idx>()` in spec
/// code.
macro_rules! regs {
    ( @build $( $idx:literal $exec_name:ident $spec_name:ident )* ) => {
        verus! {

        impl Reg {
            $(
                pub open spec fn $spec_name() -> Reg {
                    Reg { index: U8Max::spec_from_bits($idx) }
                }

                pub exec const $exec_name: Reg
                    ensures
                        Self::$exec_name == Self::$spec_name(),
                {
                    match U8Max::new($idx) {
                        Some(index) => Reg { index },
                        None => panic!("register out of range"),
                    }
                }
            )*
        }

        } // verus!
    };
    ( $( $idx:literal ),* ) => {
        // Paste the names so the core of the macro can refer to them as plain
        // identifiers.
        paste! {
            regs!(@build $( $idx [<R $idx>] [<spec_r $idx>] )*);
        }
    };
}

regs!(0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10);
