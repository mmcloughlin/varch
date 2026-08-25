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
use num_bigint::BigInt;

use crate::boundary::Primitive;
use crate::ir::Ty;
use crate::verus::{Path, PathSegment, Type};

/// The width the library defines its bitwise operations at, by casting to a
/// machine word.
pub const NATIVE_WIDTH: u32 = 64;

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
/// four, so naming the fields rather than the global is what leaves a read of
/// the rest unsupported.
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

/// The bitvector carrier at a width: `Bits::<W>`.
fn bits_path(width: u32) -> Path {
    Path::generic("Bits", [u64::from(width)])
}

/// The constructor taking a value at a width: `Bits::<W>::new`.
pub fn bits_new(width: u32) -> Path {
    bits_path(width).push(PathSegment::plain("new"))
}

/// The run of bits an integer holds: `Bits::<W>::int_slice::<OFF>`.
pub fn bits_int_slice(width: u32, offset: u64) -> Path {
    bits_path(width).push(PathSegment::generic("int_slice", [offset]))
}

/// Two bitvectors joined: `Bits::<H + L>::concat::<H, L>`.
pub fn bits_concat(high: u32, low: u32) -> Path {
    bits_path(high + low).push(PathSegment::generic(
        "concat",
        [u64::from(high), u64::from(low)],
    ))
}

/// One label of an enumeration: `ShiftType::Lsl`.
pub fn label_path(ty: &str, label: &str) -> Path {
    Path::plain(type_name(ty)).push(PathSegment::plain(label_name(ty, label)))
}

/// The const generic arguments a call must be written with.
///
/// A parameter ASL writes in braces is a width, and Rust infers one an
/// argument's type already carries, so `UInt{5}(Rd)` at `Rd: Bits<5>` writes
/// none where `X{64}(n)` at `n: nat` writes its own. Matching is by value, and
/// each width an argument carries is consumed once.
pub fn width_const_generic_args(params: &[BigInt], args: &[Ty], target: &Target) -> Vec<u64> {
    let mut carried: Vec<u64> = args.iter().filter_map(Ty::width).map(u64::from).collect();
    if let Target::Associated { class, .. } = target {
        let held = class.segments.iter().flat_map(|segment| &segment.generics);
        carried.extend(held.copied());
    }
    let mut kept = Vec::new();
    for param in params {
        let param = u64::try_from(param).expect("a width parameter fits a machine word");
        if let Some(index) = carried.iter().position(|width| *width == param) {
            carried.remove(index);
        } else {
            kept.push(param);
        }
    }
    kept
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

    /// The type as the output language writes it.
    pub fn ty(self) -> Type {
        match self {
            Integer::Int => Type::Int,
            Integer::Nat => Type::Nat,
        }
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
        let calls = [
            (
                "X",
                vec![Ty::int()],
                Ty::Bits(32),
                Some(Target::Machine("x".into())),
            ),
            (
                "UInt",
                vec![Ty::Bits(32)],
                Ty::int(),
                Some(Target::Method("uint".into())),
            ),
            (
                "Zeros",
                vec![],
                Ty::Bits(32),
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
                vec![Ty::Bits(32), Ty::int()],
                Ty::Bits(32),
                Some(Target::Method("lsl".into())),
            ),
            // One the library has no definition for, and one it never sees.
            ("Reverse", vec![Ty::Bits(32)], Ty::Bits(32), None),
            ("AddWithCarry", vec![Ty::Bits(32)], Ty::Bits(32), None),
        ];
        for (callee, args, result, expected) in calls {
            assert_eq!(target(callee, &args, &result), expected, "{callee}");
        }
    }

    #[test]
    fn test_integer_of() {
        assert_eq!(Integer::of(&Ty::int()), Some(Integer::Int));
        assert_eq!(Integer::of(&Ty::int_range(0, 31)), Some(Integer::Nat));
        assert_eq!(Integer::of(&Ty::int_range(-1, 31)), Some(Integer::Int));
        assert_eq!(Integer::of(&Ty::int_exact(64)), Some(Integer::Nat));
        // A constraint allowing nothing, which the semantics never build.
        let empty = Ty::Int(ConstraintKind::WellConstrained(Vec::new()));
        assert_eq!(Integer::of(&empty), Some(Integer::Int));
        assert_eq!(Integer::of(&Ty::Bool), None);
    }
}
