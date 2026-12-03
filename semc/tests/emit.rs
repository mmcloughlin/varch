//! Tests the emitter against its expected Verus output.

use std::collections::BTreeMap;
use std::path::{Path as FilePath, PathBuf};

use asl::program::Program;
use isaspec::store::Store;

use semc::architecture::Specialization;
use semc::emit::library::Library;
use semc::emit::{Emitter, Error, Unsupported};
use semc::ir::{
    Access, Assign, Binop, Bit, BitRange, Block, Call, Effect, Expr, ExprKind, Field, FuncName,
    GetField, If, Let, Read, Semantics, Slice, Stmt, Ty, Unop, Write,
};
use semc::validate;
use semc::verus;

mod common;

use common::{Architecture, aarch64_spec_dir, asl_export_path, on_a_deep_stack, verusfmt};

/// Directory holding the file each encoding case emits.
const EXPECTED_PATH: &str = "tests/data/emit";

/// How many encodings emit a specification.
const EXPECTED_EMITTED: usize = 542;

/// The unsupported encoding counts, grouped by reason.
const EXPECTED_UNSUPPORTED: &[(&str, usize)] = &[
    ("callee: CreateAccDescAtomicOp", 168),
    ("operator: >>", 8),
    ("callee: CreateAccDescLOR", 8),
    ("state: _FPCR", 4),
    ("callee: Unimplemented", 4),
    ("state: EventRegister", 2),
    ("callee: Hint_WFI", 1),
];

/// One expression and the Verus it emits as.
struct ExprCase {
    shape: &'static str,
    expr: Expr,
    printed: &'static str,
}

/// One expression the emitter does not support.
struct ExprUnsupported {
    shape: &'static str,
    expr: Expr,
    construct: Unsupported,
}

/// One encoding's semantics and the file it emits as.
struct EncodingCase {
    name: &'static str,
    shape: &'static str,
    semantics: Semantics,
}

/// One encoding the emitter has no rule for.
struct EncodingUnsupported {
    shape: &'static str,
    body: Block,
    construct: Unsupported,
}

/// The exported ASL program the architecture is read from.
fn program() -> Program {
    Program::open(&asl_export_path()).unwrap_or_else(|err| panic!("{err:#}"))
}

/// The library an emitter is built with, checked against the architecture.
fn library(program: &Program) -> Library {
    Library::checked(program).unwrap_or_else(|err| panic!("{err:#}"))
}

/// Where the expected file for the named case lives.
fn expected_path(name: &str) -> PathBuf {
    FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join(EXPECTED_PATH)
        .join(format!("{name}.verus"))
}

/// Check source against the expected file of that name, or write it.
///
/// `UPDATE_EXPECT=1` writes rather than checking, which is how the expected
/// files are regenerated.
fn check_golden(name: &str, shape: &str, source: &str) {
    let path = expected_path(name);
    if std::env::var_os("UPDATE_EXPECT").is_some() {
        std::fs::write(&path, source)
            .unwrap_or_else(|err| panic!("writing {}: {err}", path.display()));
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("reading {}: {err}", path.display()));
    assert_eq!(source, expected, "{shape}");
}

/// Confirm a case's semantics are well formed before it is emitted.
fn check_validity(semantics: &Semantics, shape: &str) {
    let violations: Vec<String> = validate::validate(semantics)
        .iter()
        .map(ToString::to_string)
        .collect();
    assert!(violations.is_empty(), "{shape}: {}", violations.join(", "));
}

impl EncodingCase {
    /// Check the file this case emitted against its expected file.
    ///
    /// The expected file holds the semantics the case was built from as a
    /// comment, then the Verus they emit as.
    fn check(&self, file: &verus::File) {
        let formatted = verusfmt(self.name, &file.to_string()).unwrap_or_else(|diagnostics| {
            panic!("verusfmt rejected {}:\n{diagnostics}", self.shape)
        });
        let source = format!("/*\n{}*/\n\n{formatted}", self.semantics);
        check_golden(self.name, self.shape, &source);
    }
}

#[test]
fn test_emits_exprs() {
    on_a_deep_stack(|| {
        let library = library(&program());
        let emitter = Emitter::new(&library);
        for case in expr_cases() {
            let emitted = emitter
                .expr(&case.expr)
                .unwrap_or_else(|err| panic!("{} did not emit: {err:?}", case.shape));
            assert_eq!(emitted.to_string(), case.printed, "{}", case.shape);
        }
    });
}

#[test]
fn test_reports_unsupported_exprs() {
    on_a_deep_stack(|| {
        let library = library(&program());
        let emitter = Emitter::new(&library);
        for case in expr_unsupported() {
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
        let library = library(&program());
        let emitter = Emitter::new(&library);
        for case in encoding_cases() {
            check_validity(&case.semantics, case.shape);
            let file = emitter
                .file(&case.semantics)
                .unwrap_or_else(|err| panic!("{} did not emit: {err:?}", case.shape));
            case.check(&file);
        }
    });
}

#[test]
fn test_reports_unsupported_encodings() {
    on_a_deep_stack(|| {
        let library = library(&program());
        let emitter = Emitter::new(&library);
        for case in encoding_unsupported() {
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

#[test]
fn test_emits_architecture() {
    on_a_deep_stack(|| {
        let architecture = Architecture::open();
        let specializer = architecture.specializer();
        let specialization = Specialization::build(&architecture.spec, &specializer)
            .unwrap_or_else(|err| panic!("{err:#}"));
        let module = Store::new(aarch64_spec_dir()).module().unwrap();
        let library = library(&architecture.program);
        let specifications = Emitter::new(&library)
            .architecture(&architecture.program, specialization.specified(&module))
            .unwrap_or_else(|err| panic!("{err:#}"));

        assert_eq!(specifications.encodings().len(), EXPECTED_EMITTED);

        let mut unsupported: BTreeMap<String, usize> = BTreeMap::new();
        for construct in specifications.unsupported().values() {
            *unsupported.entry(construct.to_string()).or_default() += 1;
        }
        let expected: BTreeMap<String, usize> = EXPECTED_UNSUPPORTED
            .iter()
            .map(|(construct, count)| ((*construct).to_string(), *count))
            .collect();
        assert_eq!(unsupported, expected);

        // Confirm the two account for every encoding that gets a specification.
        let total: usize = EXPECTED_EMITTED + expected.values().sum::<usize>();
        assert_eq!(total, specialization.specified(&module).count());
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

/// One label of an enumeration, at the type it belongs to.
fn label(ty: &str, label: &str) -> Expr {
    Expr::new(
        Ty::Named(ty.to_string()),
        ExprKind::Label(label.to_string()),
    )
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

fn read(state: &str, access: Access, ty: Ty) -> Expr {
    Expr::new(
        ty,
        ExprKind::Read(Read {
            state: state.to_string(),
            access,
        }),
    )
}

fn fields(names: &[&str]) -> Access {
    Access::Fields(names.iter().map(|name| (*name).to_string()).collect())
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
fn expr_cases() -> Vec<ExprCase> {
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

fn value_cases() -> Vec<ExprCase> {
    vec![
        ExprCase {
            shape: "an integer literal",
            expr: Expr::int(5),
            printed: "5",
        },
        ExprCase {
            shape: "a boolean literal",
            expr: Expr::bool(true),
            printed: "true",
        },
        ExprCase {
            shape: "a bitvector literal",
            expr: bits(1, 1),
            printed: "Bits::<1>::new(1)",
        },
        ExprCase {
            shape: "an enumeration label",
            expr: label("ShiftType", "ShiftType_LSL"),
            printed: "ShiftType::Lsl",
        },
        ExprCase {
            shape: "a variable",
            expr: var("d", nat()),
            printed: "d",
        },
        ExprCase {
            shape: "a value nothing constrains",
            expr: Expr::new(Ty::Bits(1), ExprKind::Arbitrary),
            printed: "arbitrary::<Bits<1>>()",
        },
    ]
}

fn state_cases() -> Vec<ExprCase> {
    vec![
        ExprCase {
            shape: "one field of the process state",
            expr: read("PSTATE", fields(&["C"]), Ty::Bits(1)),
            printed: "state.pstate.c",
        },
        ExprCase {
            shape: "the four condition flags",
            expr: read("PSTATE", fields(&["N", "Z", "C", "V"]), Ty::Bits(4)),
            printed: "Bits::<4>::concat::<2, 2>(\
                      Bits::<2>::concat::<1, 1>(state.pstate.n, state.pstate.z), \
                      Bits::<2>::concat::<1, 1>(state.pstate.c, state.pstate.v))",
        },
        ExprCase {
            shape: "the program counter",
            expr: read("_PC", Access::Whole, Ty::Bits(64)),
            printed: "state.pc",
        },
    ]
}

fn bits_cases() -> Vec<ExprCase> {
    vec![
        ExprCase {
            shape: "a slice of a bitvector",
            expr: slice(var("v", Ty::Bits(64)), 63, 1, Ty::Bits(1)),
            printed: "v.slice::<63, 1>()",
        },
        ExprCase {
            shape: "a slice of an integer",
            expr: slice(var("sum", nat()), 0, 64, Ty::Bits(64)),
            printed: "Bits::<64>::int_slice::<0>(sum as int)",
        },
        ExprCase {
            shape: "a bit at a runtime position",
            expr: Expr::new(
                Ty::Bits(1),
                ExprKind::Bit(Bit {
                    value: Box::new(var("v", Ty::Bits(64))),
                    index: Box::new(var("i", nat())),
                }),
            ),
            printed: "v.bit(i)",
        },
        ExprCase {
            shape: "a concatenation",
            expr: Expr::new(
                Ty::Bits(4),
                ExprKind::Concat(vec![var("a", Ty::Bits(1)), var("b", Ty::Bits(3))]),
            ),
            printed: "Bits::<4>::concat::<1, 3>(a, b)",
        },
    ]
}

fn operator_cases() -> Vec<ExprCase> {
    vec![
        ExprCase {
            shape: "bitwise inversion",
            expr: Expr::unop(Ty::Bits(32), Unop::Not, var("v", Ty::Bits(32))),
            printed: "v.not()",
        },
        ExprCase {
            shape: "boolean inversion",
            expr: Expr::unop(Ty::Bool, Unop::Bnot, var("b", Ty::Bool)),
            printed: "!b",
        },
        ExprCase {
            shape: "integer negation",
            expr: Expr::unop(Ty::int(), Unop::Neg, var("x", signed())),
            printed: "-x",
        },
        ExprCase {
            shape: "bitwise and",
            expr: binop(
                Binop::And,
                var("a", Ty::Bits(32)),
                var("b", Ty::Bits(32)),
                Ty::Bits(32),
            ),
            printed: "a.and(b)",
        },
        ExprCase {
            shape: "bitvector addition",
            expr: binop(
                Binop::Add,
                var("a", Ty::Bits(64)),
                var("b", Ty::Bits(64)),
                Ty::Bits(64),
            ),
            printed: "a.add(b)",
        },
        ExprCase {
            shape: "a bitvector and an integer added",
            expr: binop(
                Binop::Add,
                var("a", Ty::Bits(64)),
                Expr::int(4),
                Ty::Bits(64),
            ),
            printed: "a.add_int(4)",
        },
        ExprCase {
            shape: "integer addition",
            expr: binop(Binop::Add, var("a", nat()), var("b", nat()), nat()),
            printed: "a + b",
        },
        ExprCase {
            shape: "division rounding down",
            expr: binop(
                Binop::Divrm,
                var("a", signed()),
                var("b", signed()),
                Ty::int(),
            ),
            printed: "divrm(a, b)",
        },
        ExprCase {
            shape: "a remainder read back as a natural",
            expr: binop(Binop::Mod, var("a", nat()), Expr::int(8), nat()),
            printed: "modulo(a as int, 8) as nat",
        },
        ExprCase {
            shape: "a sum of naturals where an int is taken",
            expr: binop(
                Binop::Mod,
                binop(Binop::Add, var("t", nat()), Expr::int(1), Ty::int()),
                Expr::int(32),
                Ty::int(),
            ),
            printed: "modulo((t + 1) as int, 32)",
        },
        ExprCase {
            shape: "an integer shifted left",
            expr: binop(Binop::Shl, var("a", nat()), Expr::int(4), nat()),
            printed: "shl(a as int, 4) as nat",
        },
        ExprCase {
            shape: "a comparison",
            expr: binop(Binop::Eq, var("a", nat()), Expr::int(31), Ty::Bool),
            printed: "a == 31",
        },
        ExprCase {
            shape: "an implication",
            expr: binop(
                Binop::Impl,
                var("a", Ty::Bool),
                var("b", Ty::Bool),
                Ty::Bool,
            ),
            printed: "a ==> b",
        },
        ExprCase {
            shape: "an asserted type conversion",
            expr: Expr::atc(Ty::int_range(0, 4), var("v", nat())),
            printed: "asserted((v >= 0) && (v <= 4), v)",
        },
    ]
}

fn call_cases() -> Vec<ExprCase> {
    vec![
        ExprCase {
            shape: "a value read as unsigned",
            expr: parameterized("UInt", &[5], vec![var("Rd", Ty::Bits(5))], nat()),
            printed: "Rd.uint()",
        },
        ExprCase {
            shape: "a value tested for zero",
            expr: parameterized("IsZero", &[64], vec![var("v", Ty::Bits(64))], Ty::Bool),
            printed: "v.is_zero()",
        },
        ExprCase {
            shape: "the count of bits set",
            expr: parameterized(
                "BitCount",
                &[8],
                vec![var("v", Ty::Bits(8))],
                Ty::int_range(0, 8),
            ),
            printed: "v.bit_count()",
        },
        ExprCase {
            shape: "the highest set bit",
            expr: parameterized(
                "HighestSetBit",
                &[32],
                vec![var("v", Ty::Bits(32))],
                Ty::int(),
            ),
            printed: "v.highest_set_bit()",
        },
        ExprCase {
            shape: "a register read",
            expr: parameterized("X", &[64], vec![var("n", nat())], Ty::Bits(64)),
            printed: "state.x::<64>(n)",
        },
        ExprCase {
            shape: "a register read at a signed index",
            expr: parameterized("X", &[64], vec![var("t", Ty::int())], Ty::Bits(64)),
            printed: "state.x::<64>(t as _)",
        },
        ExprCase {
            shape: "a register read at a literal index",
            expr: parameterized("X", &[64], vec![Expr::int(30)], Ty::Bits(64)),
            printed: "state.x::<64>(30)",
        },
        ExprCase {
            shape: "a stack pointer read",
            expr: parameterized("SP", &[64], Vec::new(), Ty::Bits(64)),
            printed: "state.sp::<64>()",
        },
        ExprCase {
            shape: "a memory read",
            expr: memory(word("address")),
            printed: "state.mem::<64>(address, accdesc)",
        },
        ExprCase {
            shape: "the descriptor of a load",
            expr: describe_access("MemOp_LOAD"),
            printed: "state.create_acc_desc_gpr(MemOp::Load, false, false, true, d)",
        },
        ExprCase {
            shape: "the descriptor of a pair load",
            expr: create_acc_desc(
                "CreateAccDescGPR",
                0,
                vec![
                    label("MemOp", "MemOp_LOAD"),
                    Expr::bool(false),
                    Expr::bool(false),
                    Expr::bool(true),
                    Expr::bool(true),
                    var("d", nat()),
                    var("n", nat()),
                ],
            ),
            printed: "state.create_acc_desc_gpr_pair(MemOp::Load, false, false, true, true, d, n)",
        },
        ExprCase {
            shape: "the descriptor of a SIMD&FP pair store",
            expr: create_acc_desc(
                "CreateAccDescASIMD",
                0,
                vec![
                    label("MemOp", "MemOp_STORE"),
                    Expr::bool(false),
                    Expr::bool(true),
                    Expr::bool(false),
                    Expr::bool(true),
                ],
            ),
            printed: "state.create_acc_desc_asimd_pair(MemOp::Store, false, true, false, true)",
        },
        ExprCase {
            shape: "a shift",
            expr: parameterized(
                "LSL",
                &[32],
                vec![var("v", Ty::Bits(32)), var("s", nat())],
                Ty::Bits(32),
            ),
            printed: "v.lsl(s)",
        },
        ExprCase {
            shape: "a shift by a signed amount",
            expr: parameterized(
                "LSL",
                &[32],
                vec![var("v", Ty::Bits(32)), var("s", signed())],
                Ty::Bits(32),
            ),
            printed: "v.lsl(s as _)",
        },
        ExprCase {
            shape: "sign extension",
            expr: parameterized(
                "SignExtend",
                &[64, 21],
                vec![var("v", Ty::Bits(21))],
                Ty::Bits(64),
            ),
            printed: "v.sign_extend::<64>()",
        },
        ExprCase {
            shape: "absolute value",
            expr: call("Abs", [], vec![var("x", signed())], Ty::int()),
            printed: "abs(x as _)",
        },
    ]
}

/// One expression per construct with no rule, and what it names.
///
/// With `encoding_unsupported`, one case for every variant of `Unsupported`.
fn expr_unsupported() -> Vec<ExprUnsupported> {
    vec![
        ExprUnsupported {
            shape: "a subprogram the library does not define",
            expr: parameterized(
                "LowestSetBit",
                &[32],
                vec![var("v", Ty::Bits(32))],
                Ty::int(),
            ),
            construct: Unsupported::Callee("LowestSetBit".to_string()),
        },
        ExprUnsupported {
            shape: "an overload the library does not define",
            expr: create_acc_desc(
                "CreateAccDescGPR",
                2,
                vec![
                    label("MemOp", "MemOp_LOAD"),
                    Expr::bool(false),
                    Expr::bool(false),
                    Expr::bool(true),
                ],
            ),
            construct: Unsupported::Callee("CreateAccDescGPR".to_string()),
        },
        ExprUnsupported {
            shape: "an operator the library does not define",
            expr: binop(Binop::Pow, var("a", nat()), Expr::int(2), nat()),
            construct: Unsupported::Operator(Binop::Pow),
        },
        ExprUnsupported {
            shape: "process state the machine does not model",
            expr: read("PSTATE", fields(&["EL"]), Ty::Bits(2)),
            construct: Unsupported::State("PSTATE.EL".to_string()),
        },
        ExprUnsupported {
            shape: "a bitwise operation above the native width",
            expr: binop(
                Binop::And,
                var("a", Ty::Bits(256)),
                var("b", Ty::Bits(256)),
                Ty::Bits(256),
            ),
            construct: Unsupported::Width(256),
        },
        ExprUnsupported {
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
        ExprUnsupported {
            shape: "a string",
            expr: Expr::new(Ty::Str, ExprKind::Str("chosen".to_string())),
            construct: Unsupported::Str,
        },
    ]
}

// Building the statement lists the encoding cases are made of.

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

/// Binds the register number an encoding's field gives, which `is_sp` tests.
fn let_index() -> Stmt {
    let_("d", nat(), uint(var("Rd", Ty::Bits(5))))
}

/// Binds a name to a value at a machine word.
fn let_word(name: &str, value: Expr) -> Stmt {
    let_(name, Ty::Bits(64), value)
}

/// A read of the register a name indexes.
fn register(index: &str) -> Expr {
    parameterized("X", &[64], vec![var(index, nat())], Ty::Bits(64))
}

/// A read of the stack pointer.
fn stack_pointer() -> Expr {
    parameterized("SP", &[64], Vec::new(), Ty::Bits(64))
}

/// The one field the cases binding a register number leave free.
fn index_field() -> Vec<Field> {
    vec![Field::new("Rd", Ty::Bits(5))]
}

/// The fields of the cases shifting register `d` right by `128 - UInt(imm7)`.
fn shift_fields() -> Vec<Field> {
    vec![
        Field::new("Rd", Ty::Bits(5)),
        Field::new("imm7", Ty::Bits(7)),
    ]
}

/// The type of the amount, never negative.
fn shift_type() -> Ty {
    Ty::int_range(1, 128)
}

/// The amount, a difference Verus types as an `int`.
fn shift_amount() -> Expr {
    binop(
        Binop::Sub,
        Expr::int(128),
        parameterized(
            "UInt",
            &[7],
            vec![var("imm7", Ty::Bits(7))],
            Ty::int_range(0, 127),
        ),
        shift_type(),
    )
}

/// Shifts register `d` right by the amount a name holds.
fn shift_register(amount: &str) -> Stmt {
    assign(
        "X",
        vec![var("d", nat())],
        parameterized(
            "LSR",
            &[64],
            vec![register("d"), var(amount, shift_type())],
            Ty::Bits(64),
        ),
    )
}

/// A conditional, rejecting arms that disagree with what it binds.
fn conditional(binds: Vec<Field>, cond: Expr, then: Block, otherwise: Block) -> Stmt {
    Stmt::If(If::new(binds, cond, then, otherwise).expect("arms agreeing with what is bound"))
}

/// The type of an access descriptor.
fn access_descriptor() -> Ty {
    Ty::Named("AccessDescriptor".to_string())
}

/// A call to one overload of a function creating an access descriptor.
fn create_acc_desc(function: &str, overload: usize, args: Vec<Expr>) -> Expr {
    Expr::call(
        access_descriptor(),
        Call::with_params(
            FuncName::overloaded(function, overload),
            Effect::Unrestricted,
            [0; 0],
            args,
        ),
    )
}

/// A call to the overload describing an access to register `d`.
fn describe_access(memop: &str) -> Expr {
    create_acc_desc(
        "CreateAccDescGPR",
        1,
        vec![
            label("MemOp", memop),
            Expr::bool(false),
            Expr::bool(false),
            Expr::bool(true),
            var("d", nat()),
        ],
    )
}

/// Binds the descriptor of an access to register `d`.
fn let_access_descriptor(memop: &str) -> Stmt {
    let_("accdesc", access_descriptor(), describe_access(memop))
}

/// A 64-bit read of memory at an address under the bound descriptor.
fn memory(address: Expr) -> Expr {
    parameterized(
        "Mem",
        &[64],
        vec![address, var("accdesc", access_descriptor())],
        Ty::Bits(64),
    )
}

/// The test for register 31, which is the condition a machine join turns on.
fn is_sp() -> Expr {
    binop(Binop::Eq, var("d", nat()), Expr::int(31), Ty::Bool)
}

/// The test for an element size other than a byte, which `size` gives.
fn size_is_not_byte() -> Expr {
    binop(Binop::Ne, var("size", Ty::Bits(2)), bits(0, 2), Ty::Bool)
}

/// A write through an accessor.
fn assign(callee: &str, args: Vec<Expr>, value: Expr) -> Stmt {
    Stmt::Assign(Assign::new(callee, [64], args, value))
}

/// One encoding per rule the fold has, each against the file it emits.
fn encoding_cases() -> Vec<EncodingCase> {
    [straight_line_cases(), conditional_cases()]
        .into_iter()
        .flatten()
        .collect()
}

fn straight_line_cases() -> Vec<EncodingCase> {
    vec![
        EncodingCase {
            name: "labelled",
            shape: "labels of two enumerations",
            semantics: encoding(Block::plain(vec![
                let_(
                    "shift",
                    Ty::Named("ShiftType".to_string()),
                    label("ShiftType", "ShiftType_LSL"),
                ),
                let_(
                    "kind",
                    Ty::Named("MBReqTypes".to_string()),
                    label("MBReqTypes", "MBReqTypes_All"),
                ),
            ])),
        },
        EncodingCase {
            name: "falls_off_the_end",
            shape: "a body that falls off the end",
            semantics: encoding_with_fields(
                vec![Field::new("Rd", Ty::Bits(5))],
                Block::plain(vec![let_("d", nat(), uint(var("Rd", Ty::Bits(5))))]),
            ),
        },
        EncodingCase {
            name: "instruction_ended",
            shape: "an instruction ended",
            semantics: encoding(Block::halting(vec![Stmt::Call(Call::with_params(
                "EndOfInstruction",
                Effect::NoReturn,
                [0; 0],
                Vec::new(),
            ))])),
        },
        EncodingCase {
            name: "register_written",
            shape: "a register written",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_word("result", stack_pointer()),
                    assign("X", vec![var("d", nat())], word("result")),
                ]),
            ),
        },
        EncodingCase {
            name: "simdfp_register_written",
            shape: "a SIMD&FP register written",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_word("result", stack_pointer()),
                    assign("V", vec![var("d", nat())], word("result")),
                ]),
            ),
        },
        EncodingCase {
            name: "difference_bound",
            shape: "a difference bound at a natural type",
            semantics: encoding_with_fields(
                shift_fields(),
                Block::plain(vec![
                    let_index(),
                    let_("shift", shift_type(), shift_amount()),
                    shift_register("shift"),
                ]),
            ),
        },
        EncodingCase {
            name: "flags_written",
            shape: "the condition flags written",
            semantics: encoding(Block::plain(vec![
                let_(
                    "nzcv",
                    Ty::Bits(4),
                    read("PSTATE", fields(&["N", "Z", "C", "V"]), Ty::Bits(4)),
                ),
                Stmt::Write(Write {
                    state: "PSTATE".to_string(),
                    access: fields(&["N", "Z", "C", "V"]),
                    value: var("nzcv", Ty::Bits(4)),
                }),
            ])),
        },
        EncodingCase {
            name: "memory_read",
            shape: "a load through memory",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_access_descriptor("MemOp_LOAD"),
                    let_word("data", memory(stack_pointer())),
                    assign("X", vec![var("d", nat())], word("data")),
                ]),
            ),
        },
        EncodingCase {
            name: "memory_written",
            shape: "a store through memory",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_access_descriptor("MemOp_STORE"),
                    assign(
                        "Mem",
                        vec![stack_pointer(), var("accdesc", access_descriptor())],
                        register("d"),
                    ),
                ]),
            ),
        },
    ]
}

fn conditional_cases() -> Vec<EncodingCase> {
    vec![
        EncodingCase {
            name: "binds_one_name",
            shape: "a conditional binding one name",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    conditional(
                        vec![Field::new("operand", Ty::Bits(64))],
                        is_sp(),
                        Block::yielding(Vec::new(), vec![stack_pointer()]),
                        Block::yielding(Vec::new(), vec![register("d")]),
                    ),
                ]),
            ),
        },
        EncodingCase {
            name: "binds_two_names",
            shape: "a conditional binding two names",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    conditional(
                        vec![
                            Field::new("scope", Ty::Bits(64)),
                            Field::new("kind", Ty::Bits(64)),
                        ],
                        is_sp(),
                        Block::yielding(Vec::new(), vec![stack_pointer(), register("d")]),
                        Block::yielding(Vec::new(), vec![register("d"), stack_pointer()]),
                    ),
                ]),
            ),
        },
        EncodingCase {
            name: "binds_difference",
            shape: "a conditional binding a difference at a natural type",
            semantics: encoding_with_fields(
                shift_fields(),
                Block::plain(vec![
                    let_index(),
                    conditional(
                        vec![Field::new("shift", shift_type())],
                        is_sp(),
                        Block::yielding(Vec::new(), vec![shift_amount()]),
                        Block::yielding(
                            Vec::new(),
                            vec![Expr::new(shift_type(), ExprKind::Int(1.into()))],
                        ),
                    ),
                    shift_register("shift"),
                ]),
            ),
        },
        EncodingCase {
            name: "machine_joined",
            shape: "the machine joined",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_word("result", stack_pointer()),
                    conditional(
                        Vec::new(),
                        is_sp(),
                        Block::plain(vec![assign("SP", Vec::new(), word("result"))]),
                        Block::plain(vec![assign("X", vec![var("d", nat())], word("result"))]),
                    ),
                ]),
            ),
        },
        EncodingCase {
            name: "unreachable_arm",
            shape: "an arm the architecture says cannot be taken",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    conditional(
                        vec![Field::new("operand", Ty::Bits(64))],
                        is_sp(),
                        Block::yielding(Vec::new(), vec![register("d")]),
                        Block::halting(vec![Stmt::Unreachable]),
                    ),
                ]),
            ),
        },
        EncodingCase {
            name: "undefined_arm",
            shape: "an arm that is not an instruction, with what follows inside the other",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    let_word("result", stack_pointer()),
                    conditional(
                        Vec::new(),
                        is_sp(),
                        Block::halting(vec![Stmt::Undefined]),
                        Block::plain(Vec::new()),
                    ),
                    assign("X", vec![var("d", nat())], word("result")),
                ]),
            ),
        },
        EncodingCase {
            name: "undefined_inner_arm",
            shape: "an arm that is not an instruction, nested in an arm of another conditional",
            semantics: encoding_with_fields(
                vec![
                    Field::new("Rd", Ty::Bits(5)),
                    Field::new("size", Ty::Bits(2)),
                ],
                Block::plain(vec![
                    let_index(),
                    conditional(
                        Vec::new(),
                        is_sp(),
                        Block::plain(vec![
                            conditional(
                                Vec::new(),
                                size_is_not_byte(),
                                Block::halting(vec![Stmt::Undefined]),
                                Block::plain(Vec::new()),
                            ),
                            assign("X", vec![var("d", nat())], stack_pointer()),
                        ]),
                        Block::plain(vec![assign("X", vec![var("d", nat())], register("d"))]),
                    ),
                ]),
            ),
        },
        EncodingCase {
            name: "else_if",
            shape: "an else arm holding only a conditional",
            semantics: encoding_with_fields(
                index_field(),
                Block::plain(vec![
                    let_index(),
                    conditional(
                        Vec::new(),
                        is_sp(),
                        Block::halting(vec![Stmt::Undefined]),
                        Block::plain(vec![conditional(
                            Vec::new(),
                            binop(Binop::Eq, var("d", nat()), Expr::int(30), Ty::Bool),
                            Block::halting(vec![Stmt::Undefined]),
                            Block::plain(Vec::new()),
                        )]),
                    ),
                    assign("X", vec![var("d", nat())], stack_pointer()),
                ]),
            ),
        },
    ]
}

/// One encoding per construct with no rule, and what it names.
///
/// With `expr_unsupported`, one case for every variant of `Unsupported`.
fn encoding_unsupported() -> Vec<EncodingUnsupported> {
    vec![
        EncodingUnsupported {
            shape: "several names bound from one value",
            body: Block::plain(vec![Stmt::LetTuple(semc::ir::LetTuple {
                binders: Vec::new(),
                value: word("pair"),
            })]),
            construct: Unsupported::TupleBinding,
        },
        EncodingUnsupported {
            shape: "a condition the architecture asserts",
            body: Block::plain(vec![Stmt::Assert(Expr::bool(true))]),
            construct: Unsupported::Assertion,
        },
        EncodingUnsupported {
            shape: "a write the machine defines no accessor for",
            body: Block::plain(vec![assign("Elem", vec![word("address")], word("result"))]),
            construct: Unsupported::Callee("Elem".to_string()),
        },
    ]
}
