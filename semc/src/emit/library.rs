//! The library defined by the `sem` crate.
//!
//! A derived specification imports `sem`'s prelude. The prelude carries the
//! machine's state and re-exports ASL's standard library from `aslstd`. This
//! module describes to the emitter which parts of the architecture the prelude
//! provides, and how to refer to them.

// Apply strict enum matching, so the inventory must decide on every primitive.
#![deny(clippy::wildcard_enum_match_arm)]

use std::str::FromStr as _;

use anyhow::{Result, bail};
use asl::program::Program;
use heck::{ToSnakeCase as _, ToUpperCamelCase as _};
use num_bigint::BigInt;
use strum::IntoStaticStr;

use crate::boundary::Primitive;
use crate::ir::Ty;
use crate::verus::{Path, PathSegment, Type, Use};

/// The width the library defines its bitwise operations at, by casting to a
/// machine word.
pub const NATIVE_WIDTH: u32 = 64;

/// One storage element the machine holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The ASL global naming it.
    state: &'static str,
    /// The field, where that global is a collection.
    field: Option<&'static str>,
    width: u32,
}

/// The storage elements the machine holds.
///
/// This list declares the subset of the architecture's global state that the
/// machine models.
const ELEMENTS: &[Element] = &[
    Element::field("PSTATE", "N", 1),
    Element::field("PSTATE", "Z", 1),
    Element::field("PSTATE", "C", 1),
    Element::field("PSTATE", "V", 1),
    Element::whole("_PC", 64),
    Element::whole("BTypeNext", 2),
];

/// What an emitted specification imports.
pub fn specification_imports() -> Vec<Use> {
    vec![Use::ghost("crate::prelude::*")]
}

/// The field of an execution holding the machine.
pub const MACHINE_FIELD: &str = "state";

/// The field of an execution holding how it ended.
pub const OUTCOME_FIELD: &str = "outcome";

/// The value of a path the architecture says cannot be taken.
pub const UNREACHABLE: &str = "unreachable";

/// `NOT`, as a method on a bitvector.
pub const BITS_NOT: &str = "not";
/// `AND`, as a method on a bitvector.
pub const BITS_AND: &str = "and";
/// `OR`, as a method on a bitvector.
pub const BITS_OR: &str = "or";
/// `EOR`, as a method on a bitvector.
pub const BITS_XOR: &str = "xor";
/// `+`, as a method on a bitvector.
pub const BITS_ADD: &str = "add";
/// `-`, as a method on a bitvector.
pub const BITS_SUB: &str = "sub";

/// `DIVRM`, as a function on an integer.
pub const INT_DIVRM: &str = "divrm";
/// `MOD`, as a function on an integer.
pub const INT_MODULO: &str = "modulo";
/// `<<`, as a function on an integer.
pub const INT_SHL: &str = "shl";

/// The boundary subprogram ending an instruction, which the machine holds no
/// definition for because retiring is an outcome rather than a call.
const RETIRES: &str = "EndOfInstruction";

/// Reports whether a call ends the instruction by retiring.
pub fn ends_instruction(callee: &str) -> bool {
    callee == RETIRES
}

/// The machine an encoding acts on: `Machine`.
pub fn machine_path() -> Path {
    Path::plain("Machine")
}

/// The result of executing one encoding: `Execution`.
pub fn execution_path() -> Path {
    Path::plain("Execution")
}

/// How an execution ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, IntoStaticStr)]
pub enum Outcome {
    Retired,
    Undefined,
}

impl Outcome {
    /// The path naming it: `Outcome::Retired`.
    pub fn path(self) -> Path {
        let ended: &'static str = self.into();
        Path::plain("Outcome").push(PathSegment::plain(ended))
    }
}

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

/// The boundary subprograms the machine defines an accessor for.
const ACCESSORS: &[&str] = &["X", "SP"];

impl Target {
    /// How the library spells a call, or nothing where it defines none.
    pub fn call(callee: &str, args: &[Ty], result: &Ty) -> Option<Target> {
        let name = subprogram_name(callee);
        if ACCESSORS.contains(&callee) {
            return Some(Target::Machine(name));
        }
        if !defines_primitive(Primitive::from_str(callee).ok()?) {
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

    /// How the library spells a write through an accessor, or nothing where
    /// the machine defines none.
    pub fn setter(callee: &str) -> Option<Target> {
        if !ACCESSORS.contains(&callee) {
            return None;
        }
        Some(Target::Machine(format!("set_{}", subprogram_name(callee))))
    }

    /// The name it is called by.
    pub fn name(&self) -> &str {
        match self {
            Target::Machine(name)
            | Target::Method(name)
            | Target::Associated { name, .. }
            | Target::Free(name) => name,
        }
    }

    /// The const generic arguments the target's own path already writes.
    pub fn written_const_generic_args(&self) -> Vec<u64> {
        match self {
            Target::Associated { class, .. } => class
                .segments
                .iter()
                .flat_map(|segment| &segment.generics)
                .copied()
                .collect(),
            Target::Machine(_) | Target::Method(_) | Target::Free(_) => Vec::new(),
        }
    }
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
            if program.global(element.state).is_none() {
                bail!(
                    "the machine holds {}, which declares no global",
                    element.state
                );
            }
        }
        Ok(Library { elements: ELEMENTS })
    }

    /// A named state element, where the whole global is modeled.
    ///
    /// Use [`Self::element_field`] for individual fields.
    pub fn element_whole(&self, state: &str) -> Option<&Element> {
        self.find(state, None)
    }

    /// The element corresponding to a single field of a state collection.
    ///
    /// Use [`Self::element_whole`] for a whole state element.
    pub fn element_field(&self, state: &str, field: &str) -> Option<&Element> {
        self.find(state, Some(field))
    }

    /// How many storage elements the machine holds for one global.
    pub fn element_count(&self, state: &str) -> usize {
        self.elements
            .iter()
            .filter(|element| element.state == state)
            .count()
    }

    /// The element the table holds a global under, at a field or whole.
    fn find(&self, state: &str, field: Option<&str>) -> Option<&Element> {
        self.elements
            .iter()
            .find(|element| element.state == state && element.field == field)
    }
}

impl Element {
    /// A global the machine holds whole.
    const fn whole(state: &'static str, width: u32) -> Element {
        Element {
            state,
            field: None,
            width,
        }
    }

    /// One field of a collection the machine holds.
    const fn field(state: &'static str, field: &'static str, width: u32) -> Element {
        Element {
            state,
            field: Some(field),
            width,
        }
    }

    /// The bits it holds.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The field within the global, where that global is a collection: `n`.
    pub fn member(&self) -> Option<String> {
        self.field.map(str::to_snake_case)
    }

    /// The path to it from the machine, such as `pstate` then `n`.
    pub fn path(&self) -> Vec<String> {
        let mut path = vec![global_name(self.state)];
        path.extend(self.member());
        path
    }
}

/// The machine's field holding one global: `pstate`.
pub fn global_name(state: &str) -> String {
    // Snake case drops the leading underscore a global name may carry.
    state.to_snake_case()
}

/// The bitvector carrier at a width: `Bits::<W>`.
pub fn bits_path(width: u32) -> Path {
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

/// A run of bits taken from a bitvector: `slice::<OFF, W>`.
pub fn bits_slice(offset: u64, width: u64) -> PathSegment {
    PathSegment::generic("slice", [offset, width])
}

/// The same operation taking an integer rather than a bitvector: `add_int`.
pub fn bits_int_method(method: &str) -> String {
    format!("{method}_int")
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
pub fn width_const_generic_args(params: &[BigInt], passed: &[Ty], target: &Target) -> Vec<u64> {
    let mut carried: Vec<u64> = passed.iter().filter_map(Ty::width).map(u64::from).collect();
    carried.extend(target.written_const_generic_args());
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

/// The Verus spelling of a type name.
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

    /// The type as Verus writes it.
    pub fn ty(self) -> Type {
        match self {
            Integer::Int => Type::Int,
            Integer::Nat => Type::Nat,
        }
    }
}

/// Reports whether the library defines a primitive.
fn defines_primitive(op: Primitive) -> bool {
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
    use super::{Integer, Target, bits_path, label_name, subprogram_name, type_name};
    use crate::ir::{ConstraintKind, Ty};

    #[test]
    fn test_names() {
        // The three the rule cannot produce, and one of each shape it can.
        assert_eq!(subprogram_name("UInt"), "uint");
        assert_eq!(subprogram_name("SInt"), "sint");
        assert_eq!(subprogram_name("MOD"), "modulo");
        assert_eq!(subprogram_name("IsZeroBit"), "is_zero_bit");
        assert_eq!(subprogram_name("DIVRM"), "divrm");
        assert_eq!(type_name("PSTATE"), "Pstate");
        assert_eq!(label_name("ShiftType", "ShiftType_LSL"), "Lsl");
    }

    #[test]
    fn test_setters() {
        assert_eq!(
            Target::setter("X"),
            Some(Target::Machine("set_x".to_string()))
        );
        assert_eq!(Target::setter("Mem"), None);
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
            assert_eq!(Target::call(callee, &args, &result), expected, "{callee}");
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
