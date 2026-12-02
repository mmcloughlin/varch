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
use itertools::Itertools as _;
use num_bigint::BigInt;
use strum::IntoStaticStr;

use crate::boundary::Primitive;
use crate::ir::{FuncName, Overload, Ty};
use crate::verus::{Path, PathSegment, Type, Use};

/// The width the library defines its bitwise operations at, by casting to a
/// machine word.
pub const NATIVE_WIDTH: u32 = 128;

/// A global the machine models.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Global {
    /// The global's ASL name.
    name: &'static str,
    /// How much of the global the machine models.
    modelled: Modelled,
}

/// How much of a global the machine models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Modelled {
    /// The whole global.
    Whole,
    /// Some fields of a collection.
    ///
    /// ASL requires a collection's fields to be bitvectors.
    Fields(&'static [Field]),
}

/// One field of a collection the machine models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The field's ASL name.
    name: &'static str,
    /// The field's width in bits.
    width: u32,
}

/// The globals the machine models.
const GLOBALS: &[Global] = &[
    Global {
        name: "PSTATE",
        modelled: Modelled::Fields(&[
            Field::new("N", 1),
            Field::new("Z", 1),
            Field::new("C", 1),
            Field::new("V", 1),
        ]),
    },
    Global {
        name: "_PC",
        modelled: Modelled::Whole,
    },
    Global {
        name: "BTypeNext",
        modelled: Modelled::Whole,
    },
    Global {
        name: "BranchTaken",
        modelled: Modelled::Whole,
    },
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
/// `v[i]`, as a method on a bitvector.
pub const BITS_BIT: &str = "bit";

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

/// A boundary subprogram the machine defines a method for.
#[derive(Debug, Clone)]
enum Subprogram {
    /// An accessor read through a method of its name and written through
    /// `set_` and its name: `X`.
    Accessor(&'static str),
    /// One overload of a function, called as a method.
    ///
    /// Verus has no overloading, so the machine defines a method per overload,
    /// with names distinguished by a suffix.  A call to an overload it does not
    /// define is unsupported.
    Overload(OverloadMethod),
}

/// An overload of a function the machine defines a method for.
#[derive(Debug, Clone)]
struct OverloadMethod {
    overload: Overload,
    /// Suffix appended to the function name to distinguish overloads.
    suffix: Option<&'static str>,
}

/// The boundary subprograms the machine defines a method for.
fn machine_subprograms() -> Vec<Subprogram> {
    vec![
        Subprogram::Accessor("X"),
        Subprogram::Accessor("SP"),
        Subprogram::Accessor("V"),
        Subprogram::Accessor("Mem"),
        // `CreateAccDescGPR(memop, nontemporal, privileged, tagchecked, Rt)`,
        // the overload the single-register loads and stores call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescGPR".to_string(),
                index: 1,
            },
            suffix: None,
        }),
        // `CreateAccDescGPR(memop, nontemporal, privileged, tagchecked, ispair,
        // Rt, Rt2)`, the overload the pair loads and stores call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescGPR".to_string(),
                index: 0,
            },
            suffix: Some("pair"),
        }),
        // `CreateAccDescExLDST(memop, acqrel, tagchecked, privileged, Rt)`,
        // the overload the single-register exclusives call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescExLDST".to_string(),
                index: 1,
            },
            suffix: None,
        }),
        // `CreateAccDescExLDST(memop, acqrel, tagchecked, privileged, ispair,
        // Rt, Rt2)`, the overload the exclusive pairs call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescExLDST".to_string(),
                index: 0,
            },
            suffix: Some("pair"),
        }),
        // `CreateAccDescAcqRel(memop, tagchecked, acqsc, Rt)`, the overload the
        // load-acquires and store-releases call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescAcqRel".to_string(),
                index: 1,
            },
            suffix: None,
        }),
        // `CreateAccDescASIMD(memop, nontemporal, tagchecked, privileged)`, the
        // overload the single-register SIMD&FP loads and stores call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescASIMD".to_string(),
                index: 1,
            },
            suffix: None,
        }),
        // `CreateAccDescASIMD(memop, nontemporal, tagchecked, privileged,
        // ispair)`, the overload the SIMD&FP pairs call.
        Subprogram::Overload(OverloadMethod {
            overload: Overload {
                name: "CreateAccDescASIMD".to_string(),
                index: 0,
            },
            suffix: Some("pair"),
        }),
    ]
}

impl OverloadMethod {
    /// The method's name: the function's, then the suffix if there is one.
    fn name(&self) -> String {
        let name = subprogram_name(&self.overload.name);
        match self.suffix {
            None => name,
            Some(suffix) => format!("{name}_{suffix}"),
        }
    }
}

impl Subprogram {
    /// Reports whether this is the accessor `name`.
    fn is_accessor(&self, name: &str) -> bool {
        match self {
            Subprogram::Accessor(accessor) => *accessor == name,
            Subprogram::Overload(_) => false,
        }
    }

    /// The machine method a call to it is written as.
    fn method(&self) -> String {
        match self {
            Subprogram::Accessor(name) => subprogram_name(name),
            Subprogram::Overload(method) => method.name(),
        }
    }

    /// Check that no two subprograms are called through one method.
    fn check_methods(subprograms: &[Subprogram]) -> Result<()> {
        if let Some(method) = subprograms
            .iter()
            .map(Subprogram::method)
            .duplicates()
            .next()
        {
            bail!("two subprograms are called through the method {method}");
        }
        Ok(())
    }

    /// Reports whether a call is to this subprogram.
    fn matches(&self, callee: &FuncName) -> bool {
        match self {
            // An accessor's overloads are its getter and setter, which a read
            // and a write already tell apart.
            Subprogram::Accessor(name) => callee.name() == name,
            Subprogram::Overload(method) => match callee {
                FuncName::Overloaded(called) => *called == method.overload,
                FuncName::Plain(_) => false,
            },
        }
    }

    /// Check that the program declares this subprogram.
    fn check(&self, program: &Program) -> Result<()> {
        match self {
            Subprogram::Accessor(name) => {
                if program.overloads(name).is_none() {
                    bail!(
                        "the machine defines the accessor {name}, which the program does not declare"
                    );
                }
            }
            Subprogram::Overload(method) => {
                let function = FuncName::Overloaded(method.overload.clone());
                if !function.is_declared_in(program) {
                    bail!("the machine defines {function:?}, which the program does not declare");
                }
            }
        }
        Ok(())
    }
}

impl Target {
    /// The name it is called by.
    pub fn name(&self) -> &str {
        match self {
            Target::Machine(name)
            | Target::Method(name)
            | Target::Associated { name, .. }
            | Target::Free(name) => name,
        }
    }

    /// The const generic arguments a call to it is written with.
    ///
    /// ASL writes a call's widths in braces. A method on the machine takes
    /// each as a const generic of its own, and a library operation leaves out
    /// those Rust infers from its arguments' types.
    pub fn const_generic_args(&self, params: &[BigInt], passed: &[Ty]) -> Vec<u64> {
        let params = params
            .iter()
            .map(|param| u64::try_from(param).expect("a width parameter fits a machine word"));
        match self {
            Target::Machine(_) => params.collect(),
            Target::Method(_) | Target::Associated { .. } | Target::Free(_) => {
                // Take a width to be inferred where an argument's type, or the
                // target's own path, has a width of the same value, matching
                // each once. This compares values rather than parameters,
                // which is enough for the library's operations.
                let mut inferable: Vec<u64> =
                    passed.iter().filter_map(Ty::width).map(u64::from).collect();
                inferable.extend(self.written_const_generic_args());
                let mut kept = Vec::new();
                for param in params {
                    if let Some(index) = inferable.iter().position(|width| *width == param) {
                        inferable.remove(index);
                    } else {
                        kept.push(param);
                    }
                }
                kept
            }
        }
    }

    /// The const generic arguments the target's own path already writes.
    fn written_const_generic_args(&self) -> Vec<u64> {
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
    globals: &'static [Global],
    subprograms: Vec<Subprogram>,
}

impl Library {
    /// The library this crate carries, checked against a program.
    pub fn checked(program: &Program) -> Result<Library> {
        let library = Library {
            globals: GLOBALS,
            subprograms: machine_subprograms(),
        };
        for global in library.globals {
            if program.global(global.name).is_none() {
                bail!("the program declares no global {}", global.name);
            }
        }
        for subprogram in &library.subprograms {
            subprogram.check(program)?;
        }
        Subprogram::check_methods(&library.subprograms)?;
        Ok(library)
    }

    /// How the library spells a call, or nothing where it defines none.
    pub fn call(&self, callee: &FuncName, args: &[Ty], result: &Ty) -> Option<Target> {
        if let Some(subprogram) = self
            .subprograms
            .iter()
            .find(|subprogram| subprogram.matches(callee))
        {
            return Some(Target::Machine(subprogram.method()));
        }
        let name = callee.name();
        if !defines_primitive(Primitive::from_str(name).ok()?) {
            return None;
        }
        let name = subprogram_name(name);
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
    pub fn setter(&self, callee: &str) -> Option<Target> {
        if !self
            .subprograms
            .iter()
            .any(|subprogram| subprogram.is_accessor(callee))
        {
            return None;
        }
        Some(Target::Machine(format!("set_{}", subprogram_name(callee))))
    }

    /// How much the machine models of the global by this name.
    pub fn modelled(&self, name: &str) -> Option<&'static Modelled> {
        self.globals
            .iter()
            .find(|global| global.name == name)
            .map(|global| &global.modelled)
    }
}

impl Field {
    const fn new(name: &'static str, width: u32) -> Field {
        Field { name, width }
    }

    /// The field's ASL name.
    pub fn name(&self) -> &'static str {
        self.name
    }

    /// The field's width in bits.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// The Verus field holding this field: `n`.
    pub fn member(&self) -> String {
        self.name.to_snake_case()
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
        | Primitive::BitCount
        | Primitive::HighestSetBit
        | Primitive::ZeroExtend
        | Primitive::SignExtend
        | Primitive::Replicate
        | Primitive::Lsl
        | Primitive::Lsr
        | Primitive::Asr
        | Primitive::Ror => true,
        Primitive::Len
        | Primitive::Min
        | Primitive::Max
        | Primitive::LowestSetBit
        | Primitive::HighestSetBitNz
        | Primitive::LowestSetBitNz => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        GLOBALS, Integer, Library, OverloadMethod, Subprogram, Target, bits_path, label_name,
        machine_subprograms, subprogram_name, type_name,
    };
    use crate::ir::{ConstraintKind, FuncName, Overload, Ty};

    /// The library as the crate defines it, unchecked against a program.
    fn library() -> Library {
        Library {
            globals: GLOBALS,
            subprograms: machine_subprograms(),
        }
    }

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
        let library = library();
        assert_eq!(
            library.setter("X"),
            Some(Target::Machine("set_x".to_string()))
        );
        assert_eq!(
            library.setter("Mem"),
            Some(Target::Machine("set_mem".to_string()))
        );
        assert_eq!(
            library.setter("V"),
            Some(Target::Machine("set_v".to_string()))
        );
        // An accessor the machine does not define.
        assert_eq!(library.setter("Elem"), None);
    }

    #[test]
    fn test_check_methods() {
        Subprogram::check_methods(&machine_subprograms()).unwrap();
        // Two overloads of one name, neither with a suffix.
        let unsuffixed = [
            Subprogram::Overload(OverloadMethod {
                overload: Overload {
                    name: "CreateAccDescGPR".to_string(),
                    index: 0,
                },
                suffix: None,
            }),
            Subprogram::Overload(OverloadMethod {
                overload: Overload {
                    name: "CreateAccDescGPR".to_string(),
                    index: 1,
                },
                suffix: None,
            }),
        ];
        assert!(Subprogram::check_methods(&unsuffixed).is_err());
    }

    #[test]
    fn test_targets() {
        let accdesc = Ty::Named("AccessDescriptor".to_string());
        let create_acc_desc_gpr = vec![
            Ty::Named("MemOp".to_string()),
            Ty::Bool,
            Ty::Bool,
            Ty::Bool,
            Ty::int(),
        ];
        let create_acc_desc_gpr_pair = vec![
            Ty::Named("MemOp".to_string()),
            Ty::Bool,
            Ty::Bool,
            Ty::Bool,
            Ty::Bool,
            Ty::int(),
            Ty::int(),
        ];
        let calls = [
            (
                "X".into(),
                vec![Ty::int()],
                Ty::Bits(32),
                Some(Target::Machine("x".into())),
            ),
            (
                FuncName::overloaded("Mem", 0),
                vec![Ty::Bits(64), accdesc.clone()],
                Ty::Bits(64),
                Some(Target::Machine("mem".into())),
            ),
            // The two overloads the machine defines, and one it does not.
            (
                FuncName::overloaded("CreateAccDescGPR", 1),
                create_acc_desc_gpr.clone(),
                accdesc.clone(),
                Some(Target::Machine("create_acc_desc_gpr".into())),
            ),
            (
                FuncName::overloaded("CreateAccDescGPR", 0),
                create_acc_desc_gpr_pair,
                accdesc.clone(),
                Some(Target::Machine("create_acc_desc_gpr_pair".into())),
            ),
            (
                FuncName::overloaded("CreateAccDescGPR", 2),
                create_acc_desc_gpr[..4].to_vec(),
                accdesc,
                None,
            ),
            (
                "UInt".into(),
                vec![Ty::Bits(32)],
                Ty::int(),
                Some(Target::Method("uint".into())),
            ),
            (
                "Zeros".into(),
                vec![],
                Ty::Bits(32),
                Some(Target::Associated {
                    class: bits_path(32),
                    name: "zeros".into(),
                }),
            ),
            (
                "Abs".into(),
                vec![Ty::int()],
                Ty::int(),
                Some(Target::Free("abs".into())),
            ),
            // A primitive the enumeration spells differently from its variant.
            (
                "LSL".into(),
                vec![Ty::Bits(32), Ty::int()],
                Ty::Bits(32),
                Some(Target::Method("lsl".into())),
            ),
            // A method whose result is wider than its argument.
            (
                "Replicate".into(),
                vec![Ty::Bits(8)],
                Ty::Bits(64),
                Some(Target::Method("replicate".into())),
            ),
            // One the library has no definition for, and one it never sees.
            ("LowestSetBit".into(), vec![Ty::Bits(32)], Ty::int(), None),
            (
                "AddWithCarry".into(),
                vec![Ty::Bits(32)],
                Ty::Bits(32),
                None,
            ),
        ];
        let library = library();
        for (callee, args, result, expected) in calls {
            assert_eq!(
                library.call(&callee, &args, &result),
                expected,
                "{callee:?}"
            );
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
