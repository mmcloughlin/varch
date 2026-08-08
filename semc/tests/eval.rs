//! The evaluation rules against the reference.
//!
//! Each rule that evaluates states an assertion in ASL, which `aslref`
//! executes, so what evaluation computes is checked against Arm's
//! implementation rather than against a second reading of the specification.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use num_bigint::BigInt;
use strum::VariantArray as _;

use semc::boundary::Primitive;
use semc::eval::{binop, primitive, unop};
use semc::ir::{Binop, Call, Effect, Expr, Ty, Unop};
use semc::value::Value;

fn bits(value: u32, width: u32) -> Value {
    Value::bits(value, width).expect("fits")
}

/// One primitive applied to arguments, and what it evaluates to.
struct Case {
    op: Primitive,
    params: Vec<BigInt>,
    args: Vec<Value>,
    value: Option<Value>,
}

fn case(op: Primitive, params: &[u32], args: Vec<Value>, value: Option<Value>) -> Case {
    Case {
        op,
        params: params.iter().copied().map(BigInt::from).collect(),
        args,
        value,
    }
}

/// Every primitive with a known argument set, and what it evaluates to.
///
/// One row per variant, so a rule that is absent fails here rather than
/// quietly never evaluating.
fn cases() -> Vec<Case> {
    vec![
        case(
            Primitive::UInt,
            &[8],
            vec![bits(0b1001_0000, 8)],
            Some(Value::int(144)),
        ),
        case(
            Primitive::SInt,
            &[8],
            vec![bits(0b1001_0000, 8)],
            Some(Value::int(-112)),
        ),
        case(Primitive::Len, &[8], vec![bits(0, 8)], Some(Value::int(8))),
        case(
            Primitive::IsZero,
            &[8],
            vec![bits(0, 8)],
            Some(Value::Bool(true)),
        ),
        case(
            Primitive::IsOnes,
            &[8],
            vec![bits(0xff, 8)],
            Some(Value::Bool(true)),
        ),
        case(
            Primitive::IsZeroBit,
            &[8],
            vec![bits(0, 8)],
            Some(bits(1, 1)),
        ),
        case(Primitive::Zeros, &[4], vec![], Some(bits(0, 4))),
        case(Primitive::Ones, &[4], vec![], Some(bits(0b1111, 4))),
        case(
            Primitive::BitCount,
            &[4],
            vec![bits(0b1011, 4)],
            Some(Value::int(3)),
        ),
        case(
            Primitive::Abs,
            &[],
            vec![Value::int(-5)],
            Some(Value::int(5)),
        ),
        case(
            Primitive::Min,
            &[],
            vec![Value::int(3), Value::int(7)],
            Some(Value::int(3)),
        ),
        case(
            Primitive::Max,
            &[],
            vec![Value::int(3), Value::int(7)],
            Some(Value::int(7)),
        ),
        case(
            Primitive::HighestSetBit,
            &[8],
            vec![bits(0b0010_0100, 8)],
            Some(Value::int(5)),
        ),
        case(
            Primitive::LowestSetBit,
            &[8],
            vec![bits(0b0010_0100, 8)],
            Some(Value::int(2)),
        ),
        case(
            Primitive::HighestSetBitNz,
            &[8],
            vec![bits(0b0010_0100, 8)],
            Some(Value::int(5)),
        ),
        case(
            Primitive::LowestSetBitNz,
            &[8],
            vec![bits(0b0010_0100, 8)],
            Some(Value::int(2)),
        ),
        case(
            Primitive::ZeroExtend,
            &[8, 4],
            vec![bits(0b1010, 4)],
            Some(bits(0b0000_1010, 8)),
        ),
        case(
            Primitive::SignExtend,
            &[8, 4],
            vec![bits(0b1010, 4)],
            Some(bits(0b1111_1010, 8)),
        ),
        case(
            Primitive::Extend,
            &[8, 4],
            vec![bits(0b1010, 4), Value::Bool(true)],
            Some(bits(0b0000_1010, 8)),
        ),
        case(
            Primitive::Replicate,
            &[8, 4],
            vec![bits(0b1010, 4)],
            Some(bits(0b1010_1010, 8)),
        ),
        case(
            Primitive::Reverse,
            &[8],
            vec![bits(0b1010_0011, 8), Value::int(4)],
            Some(bits(0b0011_1010, 8)),
        ),
        case(
            Primitive::DecodeBitMasks,
            &[64],
            vec![bits(0, 1), bits(0, 6), bits(0, 6)],
            None,
        ),
        case(
            Primitive::ExtendReg,
            &[64],
            vec![Value::int(0), Value::int(0), Value::int(0)],
            None,
        ),
        case(
            Primitive::Lsl,
            &[8],
            vec![bits(0b0000_1111, 8), Value::int(2)],
            Some(bits(0b0011_1100, 8)),
        ),
        case(
            Primitive::Lsr,
            &[8],
            vec![bits(0b1111_0000, 8), Value::int(2)],
            Some(bits(0b0011_1100, 8)),
        ),
        case(
            Primitive::Asr,
            &[8],
            vec![bits(0b1111_0000, 8), Value::int(2)],
            Some(bits(0b1111_1100, 8)),
        ),
        case(
            Primitive::Ror,
            &[8],
            vec![bits(0b0000_0011, 8), Value::int(1)],
            Some(bits(0b1000_0001, 8)),
        ),
        // Past the width a shift empties and a rotation wraps, which is the
        // pair the reference states separately.
        case(
            Primitive::Lsl,
            &[8],
            vec![bits(0b0000_1111, 8), Value::int(9)],
            Some(bits(0, 8)),
        ),
        case(
            Primitive::Ror,
            &[8],
            vec![bits(0b0000_0011, 8), Value::int(9)],
            Some(bits(0b1000_0001, 8)),
        ),
        // The amount stops one short of the width, so the sign fills.
        case(
            Primitive::Asr,
            &[8],
            vec![bits(0b1111_0000, 8), Value::int(20)],
            Some(bits(0xff, 8)),
        ),
    ]
}

/// One operation over known values, and the type ASL infers for it.
struct Operation {
    ty: Ty,
    op: Binop,
    left: Value,
    right: Value,
}

fn operation(ty: Ty, op: Binop, left: Value, right: Value) -> Operation {
    Operation {
        ty,
        op,
        left,
        right,
    }
}

/// The operator rules whose answer the specification alone does not settle.
///
/// Rounding, wrapping and the operand types addition takes are each read off
/// the reference, so each is stated back to it.
fn operations() -> Vec<Operation> {
    vec![
        operation(Ty::int(), Binop::Divrm, Value::int(-7), Value::int(2)),
        operation(Ty::int(), Binop::Mod, Value::int(-7), Value::int(2)),
        operation(Ty::int(), Binop::Div, Value::int(-6), Value::int(3)),
        operation(Ty::int(), Binop::Shr, Value::int(-8), Value::int(2)),
        operation(Ty::int(), Binop::Pow, Value::int(2), Value::int(10)),
        operation(Ty::Bool, Binop::Impl, Value::Bool(true), Value::Bool(false)),
        operation(Ty::Bool, Binop::Beq, Value::Bool(false), Value::Bool(false)),
        operation(Ty::Bits(4), Binop::And, bits(0b1100, 4), bits(0b1010, 4)),
        operation(Ty::Bits(4), Binop::Xor, bits(0b1100, 4), bits(0b1010, 4)),
        // Bitvector arithmetic wraps at the width, and takes an integer on the
        // right as well as a bitvector.
        operation(Ty::Bits(4), Binop::Add, bits(0b1110, 4), bits(0b0011, 4)),
        operation(Ty::Bits(4), Binop::Sub, bits(0b0001, 4), bits(0b0010, 4)),
        operation(Ty::Bits(4), Binop::Add, bits(0b1110, 4), Value::int(3)),
        operation(Ty::Bits(4), Binop::Sub, bits(0b0001, 4), Value::int(2)),
    ]
}

#[test]
fn test_evaluates_every_primitive() {
    let cases = cases();
    for variant in Primitive::VARIANTS {
        let listed = cases.iter().any(|case| case.op == *variant);
        assert!(listed, "{} has no case", variant.name());
    }
    for case in &cases {
        let name = case.op.name();
        let value = primitive(case.op, &case.params, &case.args)
            .unwrap_or_else(|err| panic!("{name}: {err:#}"));
        assert_eq!(value, case.value, "{name}");
    }
}

#[test]
fn test_agrees_with_the_reference() {
    let mut assertions = Vec::new();
    for case in cases() {
        // What evaluation computes, rather than what the table expects, so this
        // stands on its own as a check of the rules.
        let name = case.op.name();
        let value = primitive(case.op, &case.params, &case.args)
            .unwrap_or_else(|err| panic!("{name}: {err:#}"));
        let Some(value) = value else {
            continue;
        };
        let args = case
            .args
            .into_iter()
            .map(|arg| arg.into_expr().expect("an argument expression"))
            .collect();
        let call = Call::with_params(name, Effect::Pure, case.params, args);
        assertions.push(assertion(Expr::call(value.ty(), call), value));
    }
    for operation in operations() {
        let value = binop(
            operation.ty.clone(),
            operation.op,
            operation.left.clone(),
            operation.right.clone(),
        )
        .expect("no error");
        assert!(value.is_known(), "{:?} did not evaluate", operation.op);
        let left = operation.left.into_expr().expect("a left expression");
        let right = operation.right.into_expr().expect("a right expression");
        assertions.push(assertion(
            Expr::binop(operation.ty, operation.op, left, right),
            value,
        ));
    }
    let complement = unop(Ty::Bits(4), Unop::Not, bits(0b1010, 4)).expect("no error");
    let operand = bits(0b1010, 4).into_expr().expect("an operand expression");
    assertions.push(assertion(
        Expr::unop(Ty::Bits(4), Unop::Not, operand),
        complement,
    ));

    assert_reference_agrees(&assertions);
}

/// An operation and the value evaluation says it has.
struct Assertion {
    operation: Expr,
    value: Expr,
}

fn assertion(operation: Expr, value: Value) -> Assertion {
    Assertion {
        operation,
        value: value.into_expr().expect("an evaluated expression"),
    }
}

/// Run the assertions under the reference, with the architecture in scope.
fn assert_reference_agrees(assertions: &[Assertion]) {
    let mut source = String::from("func main() => integer\nbegin\n");
    for (index, assertion) in assertions.iter().enumerate() {
        // The architecture's own subprograms are not declared readonly, and an
        // assertion may only call one that is, so each result is bound first.
        let (operation, value) = (&assertion.operation, &assertion.value);
        writeln!(source, "    let value_{index} = {operation};").expect("writing to a string");
        writeln!(source, "    assert value_{index} == {value};").expect("writing to a string");
    }
    source.push_str("    return 0;\nend;\n");

    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("evaluation.asl");
    std::fs::write(&path, &source).expect("writing the source");
    let output = Command::new(aslref())
        .arg("--version-eac1")
        .args(architecture())
        .arg(&path)
        .output()
        .expect("running aslref");
    assert!(
        output.status.success(),
        "the reference rejected a value:\n{source}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The architecture's ASL, which the reference needs in scope for the
/// subprograms its standard library does not define, such as `IsZeroBit`.
fn architecture() -> Vec<PathBuf> {
    let dir = std::env::var("BIASM_ASL_DIR")
        .expect("BIASM_ASL_DIR holds the ASL bundle; run the build pipeline");
    let entries =
        std::fs::read_dir(&dir).unwrap_or_else(|err| panic!("reading {dir}: {err}; run the build"));
    let mut paths: Vec<PathBuf> = entries
        .map(|entry| entry.expect("a directory entry").path())
        .filter(|path| path.extension().is_some_and(|kind| kind == "asl"))
        .collect();
    // The reference takes its inputs in order, and the bundle's own build
    // gives no significance to which.
    paths.sort();
    assert!(!paths.is_empty(), "no ASL in {dir}; run the build pipeline");
    paths
}

/// Path to the aslref binary, supplied by the build pipeline.
fn aslref() -> PathBuf {
    let path = std::env::var("BIASM_ASLREF_PATH")
        .expect("BIASM_ASLREF_PATH points at aslref; run the build pipeline");
    let path = PathBuf::from(path);
    assert!(
        path.is_file(),
        "aslref is missing at {}; run the build pipeline",
        path.display()
    );
    path
}
