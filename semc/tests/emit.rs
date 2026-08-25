//! The emitter against the whole architecture's export.

use asl::program::Program;

use semc::emit::library::Library;
use semc::emit::{Emitter, Error, Unsupported};
use semc::ir::{Binop, BitRange, Call, Effect, Expr, ExprKind, GetField, Read, Slice, Ty, Unop};

mod common;

use common::{asl_export_path, on_a_deep_stack};

/// One expression and the Verus it emits as.
struct Case {
    shape: &'static str,
    expr: Expr,
    printed: &'static str,
}

/// One expression the emitter has no rule for.
struct UnsupportedCase {
    shape: &'static str,
    expr: Expr,
    construct: Unsupported,
}

/// The library an emitter is built with, checked against the architecture.
fn library() -> Library {
    let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
    Library::checked(&program).unwrap_or_else(|err| panic!("{err:#}"))
}

#[test]
fn test_emits_exprs() {
    on_a_deep_stack(|| {
        let library = library();
        let emitter = Emitter::new(&library);
        for case in cases() {
            let emitted = emitter
                .expr(&case.expr)
                .unwrap_or_else(|err| panic!("{} did not emit: {err:?}", case.shape));
            assert_eq!(emitted.to_string(), case.printed, "{}", case.shape);
        }
    });
}

#[test]
fn test_reports_unsupported() {
    on_a_deep_stack(|| {
        let library = library();
        let emitter = Emitter::new(&library);
        for case in unsupported_cases() {
            match emitter.expr(&case.expr) {
                Err(Error::Unsupported(construct)) => {
                    assert_eq!(construct, case.construct, "{}", case.shape);
                }
                outcome => panic!(
                    "{}: expected {:?}, got {outcome:?}",
                    case.shape, case.construct
                ),
            }
        }
    });
}

// Building the semantics expressions the cases are made of.

fn nat() -> Ty {
    Ty::int_range(0, 31)
}

fn signed() -> Ty {
    Ty::int_range(-1, 1)
}

fn var(name: &str, ty: Ty) -> Expr {
    Expr::var(name, ty)
}

fn bits(value: u32, width: u32) -> Expr {
    Expr::bits(value, width).expect("the literal fits its width")
}

/// A call to a primitive, at the type it returns.
fn call(callee: &str, params: [i64; 0], args: Vec<Expr>, ty: Ty) -> Expr {
    Expr::call(ty, Call::with_params(callee, Effect::Pure, params, args))
}

/// The same, taking the width parameters ASL writes in braces.
fn parameterized(callee: &str, params: &[i64], args: Vec<Expr>, ty: Ty) -> Expr {
    Expr::call(
        ty,
        Call::with_params(callee, Effect::Pure, params.to_vec(), args),
    )
}

fn binop(op: Binop, left: Expr, right: Expr, ty: Ty) -> Expr {
    Expr::binop(ty, op, left, right)
}

fn read(state: &str, fields: &[&str], ty: Ty) -> Expr {
    Expr::new(
        ty,
        ExprKind::Read(Read {
            state: state.to_string(),
            fields: fields.iter().map(|field| (*field).to_string()).collect(),
        }),
    )
}

fn slice(value: Expr, offset: u32, width: u32, ty: Ty) -> Expr {
    Expr::new(
        ty,
        ExprKind::Slice(Slice {
            value: Box::new(value),
            range: BitRange::new(offset, width),
        }),
    )
}

/// One expression per rule the emitter has, and what it prints as.
fn cases() -> Vec<Case> {
    [
        value_cases(),
        state_cases(),
        bits_cases(),
        operator_cases(),
        call_cases(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Literals, a variable, and a value nothing constrains.
fn value_cases() -> Vec<Case> {
    vec![
        Case {
            shape: "an integer literal",
            expr: Expr::int(5),
            printed: "5",
        },
        Case {
            shape: "a boolean literal",
            expr: Expr::bool(true),
            printed: "true",
        },
        Case {
            shape: "a bitvector literal",
            expr: bits(1, 1),
            printed: "Bits::<1>::new(1)",
        },
        Case {
            shape: "an enumeration label",
            expr: Expr::new(
                Ty::Named("ShiftType".to_string()),
                ExprKind::Label("ShiftType_LSL".to_string()),
            ),
            printed: "ShiftType::Lsl",
        },
        Case {
            shape: "a variable",
            expr: var("d", nat()),
            printed: "d",
        },
        Case {
            shape: "a value nothing constrains",
            expr: Expr::new(Ty::Bits(1), ExprKind::Arbitrary),
            printed: "arbitrary()",
        },
    ]
}

/// Reads of the machine's storage elements.
fn state_cases() -> Vec<Case> {
    vec![
        Case {
            shape: "one field of the process state",
            expr: read("PSTATE", &["C"], Ty::Bits(1)),
            printed: "state.pstate.c",
        },
        Case {
            shape: "the four condition flags",
            expr: read("PSTATE", &["N", "Z", "C", "V"], Ty::Bits(4)),
            printed: "Bits::<4>::concat::<1, 3>(state.pstate.n, \
                      Bits::<3>::concat::<1, 2>(state.pstate.z, \
                      Bits::<2>::concat::<1, 1>(state.pstate.c, state.pstate.v)))",
        },
        Case {
            shape: "the program counter",
            expr: read("_PC", &[], Ty::Bits(64)),
            printed: "state.pc",
        },
    ]
}

/// Slices and concatenations of bitvectors.
fn bits_cases() -> Vec<Case> {
    vec![
        Case {
            shape: "a slice of a bitvector",
            expr: slice(var("v", Ty::Bits(64)), 63, 1, Ty::Bits(1)),
            printed: "v.slice::<63, 1>()",
        },
        Case {
            shape: "a slice of an integer",
            expr: slice(var("sum", nat()), 0, 64, Ty::Bits(64)),
            printed: "Bits::<64>::int_slice::<0>(sum as int)",
        },
        Case {
            shape: "a concatenation",
            expr: Expr::new(
                Ty::Bits(4),
                ExprKind::Concat(vec![var("a", Ty::Bits(1)), var("b", Ty::Bits(3))]),
            ),
            printed: "Bits::<4>::concat::<1, 3>(a, b)",
        },
    ]
}

/// Operators, and the conversion a constrained type asserts.
fn operator_cases() -> Vec<Case> {
    vec![
        Case {
            shape: "bitwise inversion",
            expr: Expr::unop(Ty::Bits(32), Unop::Not, var("v", Ty::Bits(32))),
            printed: "v.not()",
        },
        Case {
            shape: "boolean inversion",
            expr: Expr::unop(Ty::Bool, Unop::Bnot, var("b", Ty::Bool)),
            printed: "!b",
        },
        Case {
            shape: "integer negation",
            expr: Expr::unop(Ty::int(), Unop::Neg, var("x", signed())),
            printed: "-x",
        },
        Case {
            shape: "bitwise and",
            expr: binop(
                Binop::And,
                var("a", Ty::Bits(32)),
                var("b", Ty::Bits(32)),
                Ty::Bits(32),
            ),
            printed: "a.and(b)",
        },
        Case {
            shape: "bitvector addition",
            expr: binop(
                Binop::Add,
                var("a", Ty::Bits(64)),
                var("b", Ty::Bits(64)),
                Ty::Bits(64),
            ),
            printed: "a.add(b)",
        },
        Case {
            shape: "a bitvector and an integer added",
            expr: binop(
                Binop::Add,
                var("a", Ty::Bits(64)),
                Expr::int(4),
                Ty::Bits(64),
            ),
            printed: "a.add_int(4)",
        },
        Case {
            shape: "integer addition",
            expr: binop(Binop::Add, var("a", nat()), var("b", nat()), nat()),
            printed: "a + b",
        },
        Case {
            shape: "division rounding down",
            expr: binop(
                Binop::Divrm,
                var("a", signed()),
                var("b", signed()),
                Ty::int(),
            ),
            printed: "divrm(a, b)",
        },
        Case {
            shape: "a remainder read back as a natural",
            expr: binop(Binop::Mod, var("a", nat()), Expr::int(8), nat()),
            printed: "modulo(a as int, 8) as nat",
        },
        Case {
            shape: "an integer shifted left",
            expr: binop(Binop::Shl, var("a", nat()), Expr::int(4), nat()),
            printed: "shl(a as int, 4) as nat",
        },
        Case {
            shape: "a comparison",
            expr: binop(Binop::Eq, var("a", nat()), Expr::int(31), Ty::Bool),
            printed: "a == 31",
        },
        Case {
            shape: "an implication",
            expr: binop(
                Binop::Impl,
                var("a", Ty::Bool),
                var("b", Ty::Bool),
                Ty::Bool,
            ),
            printed: "a ==> b",
        },
        Case {
            shape: "an asserted type conversion",
            expr: Expr::atc(Ty::int_range(0, 4), var("v", nat())),
            printed: "asserted((v >= 0) && (v <= 4), v)",
        },
    ]
}

/// Calls, by the shape the library gives each.
fn call_cases() -> Vec<Case> {
    vec![
        Case {
            shape: "a value read as unsigned",
            expr: parameterized("UInt", &[5], vec![var("Rd", Ty::Bits(5))], nat()),
            printed: "Rd.uint()",
        },
        Case {
            shape: "a value tested for zero",
            expr: parameterized("IsZero", &[64], vec![var("v", Ty::Bits(64))], Ty::Bool),
            printed: "v.is_zero()",
        },
        Case {
            shape: "a register read",
            expr: parameterized("X", &[64], vec![var("n", nat())], Ty::Bits(64)),
            printed: "state.x::<64>(n)",
        },
        Case {
            shape: "a stack pointer read",
            expr: parameterized("SP", &[64], Vec::new(), Ty::Bits(64)),
            printed: "state.sp::<64>()",
        },
        Case {
            shape: "a shift",
            expr: parameterized(
                "LSL",
                &[32],
                vec![var("v", Ty::Bits(32)), var("s", nat())],
                Ty::Bits(32),
            ),
            printed: "v.lsl(s)",
        },
        Case {
            shape: "sign extension",
            expr: parameterized(
                "SignExtend",
                &[64, 21],
                vec![var("v", Ty::Bits(21))],
                Ty::Bits(64),
            ),
            printed: "v.sign_extend::<64>()",
        },
        Case {
            shape: "absolute value",
            expr: call("Abs", [], vec![var("x", signed())], Ty::int()),
            printed: "abs(x)",
        },
    ]
}

/// One expression per construct with no rule, and what it names.
fn unsupported_cases() -> Vec<UnsupportedCase> {
    vec![
        UnsupportedCase {
            shape: "a subprogram the library does not define",
            expr: parameterized("Reverse", &[32], vec![var("v", Ty::Bits(32))], Ty::Bits(32)),
            construct: Unsupported::Callee("Reverse".to_string()),
        },
        UnsupportedCase {
            shape: "process state the machine does not model",
            expr: read("PSTATE", &["EL"], Ty::Bits(2)),
            construct: Unsupported::State("PSTATE.[EL]".to_string()),
        },
        UnsupportedCase {
            shape: "a bitwise operation above the native width",
            expr: binop(
                Binop::And,
                var("a", Ty::Bits(128)),
                var("b", Ty::Bits(128)),
                Ty::Bits(128),
            ),
            construct: Unsupported::Width(128),
        },
        UnsupportedCase {
            shape: "a field of a record",
            expr: Expr::new(
                Ty::Bits(1),
                ExprKind::GetField(GetField {
                    value: Box::new(var("desc", Ty::Named("AccessDescriptor".to_string()))),
                    field: "read".to_string(),
                }),
            ),
            construct: Unsupported::RecordField("read".to_string()),
        },
        UnsupportedCase {
            shape: "a string",
            expr: Expr::new(Ty::Str, ExprKind::Str("chosen".to_string())),
            construct: Unsupported::Str,
        },
    ]
}
