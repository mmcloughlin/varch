//! What `sem` defines, and what each name is called there.
//!
//! The emitter computes a name rather than looking one up, so a hand-written
//! name in `sem` that disagrees produces generated code that does not compile.

// Apply strict enum matching, so the inventory must decide on every primitive.
#![deny(clippy::wildcard_enum_match_arm)]

use std::str::FromStr as _;

use anyhow::{Result, bail};
use asl::program::Program;
use heck::{ToSnakeCase as _, ToUpperCamelCase as _};

use crate::boundary::Primitive;
use crate::ir::Ty;
use crate::verus::Path;

/// One storage element the machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The ASL global naming it.
    pub state: &'static str,
    /// The field, where that global is a collection.
    pub field: Option<&'static str>,
    pub width: u32,
}

/// The storage elements the machine holds.
///
/// The process state declares thirty or more fields and the machine models
/// four, so naming the fields rather than the global is what declines a read
/// of the rest.
const ELEMENTS: &[Element] = &[
    Element {
        state: "PSTATE",
        field: Some("N"),
        width: 1,
    },
    Element {
        state: "PSTATE",
        field: Some("Z"),
        width: 1,
    },
    Element {
        state: "PSTATE",
        field: Some("C"),
        width: 1,
    },
    Element {
        state: "PSTATE",
        field: Some("V"),
        width: 1,
    },
    Element {
        state: "_PC",
        field: None,
        width: 64,
    },
];

/// The boundary subprograms the machine defines an accessor for.
const ACCESSORS: &[&str] = &["X", "SP"];

/// What a call becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A method on the machine: `state.x::<W>(n)`.
    Machine(String),
    /// A method on its first argument: `v.uint()`.
    Method(String),
    /// An associated function on a type: `Bits::<W>::zeros()`.
    Associated { class: Path, name: String },
    /// A free function: `abs(v)`.
    Free(String),
}

/// Which of Verus's two integer types a value takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Integer {
    Int,
    Nat,
}

/// The definitions an emitted specification may reach.
#[derive(Debug, Clone)]
pub struct Library {
    elements: &'static [Element],
}

impl Library {
    /// The library this crate carries, checked against a program.
    pub fn checked(program: &Program) -> Result<Library> {
        for element in ELEMENTS {
            if program.global_keyword(element.state).is_none() {
                bail!(
                    "the machine holds {}, which declares no global",
                    element.state
                );
            }
        }
        Ok(Library { elements: ELEMENTS })
    }

    /// Where a storage element lives, or nothing where the machine holds none.
    pub fn element(&self, state: &str, field: Option<&str>) -> Option<&Element> {
        self.elements
            .iter()
            .find(|element| element.state == state && element.field == field)
    }
}

impl Element {
    /// The path to it from the machine, such as `pstate` then `n`.
    pub fn path(&self) -> Vec<String> {
        // Snake case drops the leading underscore a global name may carry.
        let mut path = vec![self.state.to_snake_case()];
        path.extend(self.field.map(str::to_snake_case));
        path
    }
}

/// The path to the bitvector carrier at a width: `Bits::<W>`.
pub fn bits_path(width: u32) -> Path {
    Path::generic("Bits", [u64::from(width)])
}

/// How the library spells a call, or nothing where it defines none.
pub fn target(callee: &str, args: &[Ty], result: &Ty) -> Option<Target> {
    let name = subprogram_name(callee);
    if ACCESSORS.contains(&callee) {
        return Some(Target::Machine(name));
    }
    if !defines(Primitive::from_str(callee).ok()?) {
        return None;
    }
    Some(match (args.first(), result) {
        (Some(Ty::Bits(_)), _) => Target::Method(name),
        (_, Ty::Bits(width)) => Target::Associated {
            class: bits_path(*width),
            name,
        },
        _ => Target::Free(name),
    })
}

/// The Verus spelling of a subprogram, an accessor or a named operator.
pub fn subprogram_name(asl: &str) -> String {
    match asl {
        // Snake case splits the one-letter signedness prefix from its word.
        "UInt" => "uint".to_string(),
        "SInt" => "sint".to_string(),
        // `mod` is a Rust keyword.
        "MOD" => "modulo".to_string(),
        name => name.to_snake_case(),
    }
}

/// The Verus spelling of a write through an accessor.
pub fn setter_name(asl: &str) -> String {
    format!("set_{}", subprogram_name(asl))
}

/// The Verus spelling of a type name, which a collection takes from its global.
pub fn type_name(asl: &str) -> String {
    asl.to_upper_camel_case()
}

/// The Verus spelling of one label of the named enumeration.
pub fn label_name(ty: &str, asl: &str) -> String {
    asl.strip_prefix(ty)
        .and_then(|rest| rest.strip_prefix('_'))
        .unwrap_or(asl)
        .to_upper_camel_case()
}

impl Integer {
    /// The type an ASL integer's constraint calls for.
    pub fn of(ty: &Ty) -> Option<Integer> {
        let Ty::Int(kind) = ty else {
            return None;
        };
        Some(if kind.is_nonnegative() {
            Integer::Nat
        } else {
            Integer::Int
        })
    }
}

/// Reports whether the library defines a primitive.
fn defines(op: Primitive) -> bool {
    match op {
        Primitive::UInt
        | Primitive::SInt
        | Primitive::IsZero
        | Primitive::IsOnes
        | Primitive::IsZeroBit
        | Primitive::Zeros
        | Primitive::Ones
        | Primitive::Abs
        | Primitive::ZeroExtend
        | Primitive::SignExtend
        | Primitive::Lsl
        | Primitive::Lsr
        | Primitive::Asr
        | Primitive::Ror => true,
        Primitive::Len
        | Primitive::BitCount
        | Primitive::Min
        | Primitive::Max
        | Primitive::HighestSetBit
        | Primitive::LowestSetBit
        | Primitive::HighestSetBitNz
        | Primitive::LowestSetBitNz
        | Primitive::Extend
        | Primitive::Replicate
        | Primitive::Reverse
        | Primitive::DecodeBitMasks
        | Primitive::ExtendReg => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Integer, Target, bits_path, label_name, setter_name, subprogram_name, target, type_name,
    };
    use crate::ir::{ConstraintKind, Ty};

    #[test]
    fn test_names() {
        // The three the rule cannot produce, and one of each shape it can.
        assert_eq!(subprogram_name("UInt"), "uint");
        assert_eq!(subprogram_name("SInt"), "sint");
        assert_eq!(subprogram_name("MOD"), "modulo");
        assert_eq!(subprogram_name("IsZeroBit"), "is_zero_bit");
        assert_eq!(subprogram_name("DIVRM"), "divrm");
        assert_eq!(setter_name("X"), "set_x");
        assert_eq!(type_name("PSTATE"), "Pstate");
        assert_eq!(label_name("ShiftType", "ShiftType_LSL"), "Lsl");
    }

    #[test]
    fn test_targets() {
        let bits = || Ty::Bits(32);
        let calls = [
            (
                "X",
                vec![Ty::int()],
                bits(),
                Some(Target::Machine("x".into())),
            ),
            (
                "UInt",
                vec![bits()],
                Ty::int(),
                Some(Target::Method("uint".into())),
            ),
            (
                "Zeros",
                vec![],
                bits(),
                Some(Target::Associated {
                    class: bits_path(32),
                    name: "zeros".into(),
                }),
            ),
            (
                "Abs",
                vec![Ty::int()],
                Ty::int(),
                Some(Target::Free("abs".into())),
            ),
            // A primitive the enumeration spells differently from its variant.
            (
                "LSL",
                vec![bits(), Ty::int()],
                bits(),
                Some(Target::Method("lsl".into())),
            ),
            // One the library has no definition for, and one it never sees.
            ("Reverse", vec![bits()], bits(), None),
            ("AddWithCarry", vec![bits()], bits(), None),
        ];
        for (callee, args, result, expected) in calls {
            assert_eq!(target(callee, &args, &result), expected, "{callee}");
        }
    }

    #[test]
    fn test_integer_of() {
        let range = |low: i64, high: i64| Ty::Int(ConstraintKind::range(low, high));
        assert_eq!(Integer::of(&Ty::int()), Some(Integer::Int));
        assert_eq!(Integer::of(&range(0, 31)), Some(Integer::Nat));
        assert_eq!(Integer::of(&range(-1, 31)), Some(Integer::Int));
        assert_eq!(
            Integer::of(&Ty::Int(ConstraintKind::exact(64))),
            Some(Integer::Nat)
        );
        // A constraint allowing nothing, which no residual carries.
        let empty = Ty::Int(ConstraintKind::WellConstrained(Vec::new()));
        assert_eq!(Integer::of(&empty), Some(Integer::Int));
        assert_eq!(Integer::of(&Ty::Bool), None);
    }
}
