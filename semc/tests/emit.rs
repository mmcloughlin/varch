//! Tests the emitter against its expected Verus output.

use std::path::{Path as FilePath, PathBuf};

use asl::program::Program;

use semc::emit::library::Library;
use semc::emit::{Emitter, Error, Unsupported};
use semc::ir::{
    Assign, Binop, BitRange, Block, Call, Effect, Expr, ExprKind, Field, GetField, If, Let, Read,
    Semantics, Slice, Stmt, Ty, Unop, Write,
};
use semc::verus;

mod common;

use common::{asl_export_path, on_a_deep_stack, verusfmt};

/// Directory holding the file each body case emits.
const EXPECTED_PATH: &str = "tests/data/emit";

/// One expression and the Verus it emits as.
struct Case {
    shape: &'static str,
    expr: Expr,
    printed: &'static str,
}

/// One expression the emitter does not support.
struct UnsupportedCase {
    shape: &'static str,
    expr: Expr,
    construct: Unsupported,
}

/// One encoding's semantics and the file it emits as.
struct BodyCase {
    name: &'static str,
    shape: &'static str,
    semantics: Semantics,
}

/// One statement list the emitter has no rule for.
struct UnsupportedBody {
    shape: &'static str,
    body: Block,
    construct: Unsupported,
}

/// The library an emitter is built with, checked against the architecture.
fn library() -> Library {
    let program = Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"));
    Library::checked(&program).unwrap_or_else(|err| panic!("{err:#}"))
}

/// Where the expected file for the named case lives.
fn expected_path(name: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join(EXPECTED_PATH)
        .join(format!("{name}.verus"))
}

/// The expected file for the named case.
fn read_expected(name: &str) -> String {
    let path = expected_path(name);
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}

/// One case's file: the semantics it was built from, then the Verus emitted.
fn case_source(case: &BodyCase, file: &verus::File) -> String {
    let formatted = verusfmt(case.name, &file.to_string())
        .unwrap_or_else(|diagnostics| panic!("verusfmt rejected {}:\n{diagnostics}", case.shape));
    format!("/*\n{}*/\n\n{formatted}", case.semantics)
}

/// Reports whether the run writes the expected files rather than checking them.
fn writes_expected() -> bool {
    std::env::var_os("UPDATE_EXPECT").is_some()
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

#[test]
fn test_emits_files() {
    on_a_deep_stack(|| {
        let library = library();
        let emitter = Emitter::new(&library);
        for case in body_cases() {
            let file = emitter
                .file(&case.semantics)
                .unwrap_or_else(|err| panic!("{} did not emit: {err:?}", case.shape));
            let source = case_source(&case, &file);
            if writes_expected() {
                std::fs::write(expected_path(case.name), &source).expect("writing the expected");
            } else {
                assert_eq!(source, read_expected(case.name), "{}", case.shape);
            }
        }
    });
}

#[test]
fn test_reports_unsupported_stmts() {
    on_a_deep_stack(|| {
        let library = library();
        let emitter = Emitter::new(&library);
        for case in unsupported_bodies() {
            match emitter.file(&encoding(case.body)) {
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

/// One case per rule the emitter has.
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
///
/// With `unsupported_bodies`, one case for every variant of `Unsupported`,
/// which is what an encoding that does not emit is reported as.
fn unsupported_cases() -> Vec<UnsupportedCase> {
    vec![
        UnsupportedCase {
            shape: "a subprogram the library does not define",
            expr: parameterized("Reverse", &[32], vec![var("v", Ty::Bits(32))], Ty::Bits(32)),
            construct: Unsupported::Callee("Reverse".to_string()),
        },
        UnsupportedCase {
            shape: "an operator the library does not define",
            expr: binop(Binop::Pow, var("a", nat()), Expr::int(2), nat()),
            construct: Unsupported::Operator(Binop::Pow),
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

// Building the statement lists the body cases are made of.

/// An encoding whose semantics are one statement list.
fn encoding(body: Block) -> Semantics {
    encoding_with_fields(Vec::new(), body)
}

/// The same, taking the fields the encoding leaves free.
fn encoding_with_fields(params: Vec<Field>, body: Block) -> Semantics {
    Semantics {
        encoding: "ENC".to_string(),
        function: "instr_enc".to_string(),
        params,
        body,
    }
}

fn let_(name: &str, ty: Ty, value: Expr) -> Stmt {
    Stmt::Let(Let {
        name: name.to_string(),
        ty,
        value,
    })
}

fn uint(value: Expr) -> Expr {
    parameterized("UInt", &[5], vec![value], nat())
}

fn word(name: &str) -> Expr {
    var(name, Ty::Bits(64))
}

/// A conditional, rejecting arms that disagree with what it binds.
fn conditional(binds: Vec<Field>, cond: Expr, then: Block, otherwise: Block) -> Stmt {
    Stmt::If(If::new(binds, cond, then, otherwise).expect("arms agreeing with what is bound"))
}

/// A register read as unsigned, which is the condition a machine join turns on.
fn is_sp() -> Expr {
    binop(Binop::Eq, var("d", nat()), Expr::int(31), Ty::Bool)
}

/// A write through an accessor.
fn assign(callee: &str, args: Vec<Expr>, value: Expr) -> Stmt {
    Stmt::Assign(Assign::new(callee, [64], args, value))
}

/// One encoding per rule the fold has, each against the file it emits.
fn body_cases() -> Vec<BodyCase> {
    vec![
        BodyCase {
            name: "falls_off_the_end",
            shape: "a body that falls off the end",
            semantics: encoding_with_fields(
                vec![Field::new("Rd", Ty::Bits(5))],
                Block::plain(vec![let_("d", nat(), uint(var("Rd", Ty::Bits(5))))]),
            ),
        },
        BodyCase {
            name: "instruction_ended",
            shape: "an instruction ended",
            semantics: encoding(Block::halting(vec![Stmt::Call(Call::with_params(
                "EndOfInstruction",
                Effect::NoReturn,
                [0; 0],
                Vec::new(),
            ))])),
        },
        BodyCase {
            name: "register_written",
            shape: "a register written",
            semantics: encoding(Block::plain(vec![assign(
                "X",
                vec![var("d", nat())],
                word("result"),
            )])),
        },
        BodyCase {
            name: "flags_written",
            shape: "the condition flags written",
            semantics: encoding(Block::plain(vec![Stmt::Write(Write {
                state: "PSTATE".to_string(),
                fields: ["N", "Z", "C", "V"].map(str::to_string).to_vec(),
                value: var("nzcv", Ty::Bits(4)),
            })])),
        },
        BodyCase {
            name: "binds_one_name",
            shape: "a conditional binding one name",
            semantics: encoding(Block::plain(vec![conditional(
                vec![Field::new("operand", Ty::Bits(64))],
                is_sp(),
                Block::yielding(Vec::new(), vec![word("a")]),
                Block::yielding(Vec::new(), vec![word("b")]),
            )])),
        },
        BodyCase {
            name: "binds_two_names",
            shape: "a conditional binding two names",
            semantics: encoding(Block::plain(vec![conditional(
                vec![
                    Field::new("scope", Ty::Bits(64)),
                    Field::new("kind", Ty::Bits(64)),
                ],
                is_sp(),
                Block::yielding(Vec::new(), vec![word("a"), word("b")]),
                Block::yielding(Vec::new(), vec![word("b"), word("a")]),
            )])),
        },
        BodyCase {
            name: "machine_joined",
            shape: "the machine joined",
            semantics: encoding(Block::plain(vec![conditional(
                Vec::new(),
                is_sp(),
                Block::plain(vec![assign("SP", Vec::new(), word("result"))]),
                Block::plain(vec![assign("X", vec![var("d", nat())], word("result"))]),
            )])),
        },
        BodyCase {
            name: "unreachable_arm",
            shape: "an arm the architecture says cannot be taken",
            semantics: encoding(Block::plain(vec![conditional(
                vec![Field::new("operand", Ty::Bits(64))],
                is_sp(),
                Block::yielding(Vec::new(), vec![word("a")]),
                Block::halting(vec![Stmt::Unreachable]),
            )])),
        },
        BodyCase {
            name: "undefined_arm",
            shape: "an arm that is not an instruction, with what follows inside the other",
            semantics: encoding(Block::plain(vec![
                conditional(
                    Vec::new(),
                    is_sp(),
                    Block::halting(vec![Stmt::Undefined]),
                    Block::plain(Vec::new()),
                ),
                assign("X", vec![var("d", nat())], word("result")),
            ])),
        },
    ]
}

/// One statement list per construct with no rule, and what it names.
///
/// With `unsupported_cases`, one case for every variant of `Unsupported`.
fn unsupported_bodies() -> Vec<UnsupportedBody> {
    vec![
        UnsupportedBody {
            shape: "several names bound from one value",
            body: Block::plain(vec![Stmt::LetTuple(semc::ir::LetTuple {
                binders: Vec::new(),
                value: word("pair"),
            })]),
            construct: Unsupported::TupleBinding,
        },
        UnsupportedBody {
            shape: "a condition the architecture asserts",
            body: Block::plain(vec![Stmt::Assert(Expr::bool(true))]),
            construct: Unsupported::Assertion,
        },
        UnsupportedBody {
            shape: "a write the machine defines no accessor for",
            body: Block::plain(vec![assign("Mem", vec![word("address")], word("result"))]),
            construct: Unsupported::Callee("Mem".to_string()),
        },
    ]
}
