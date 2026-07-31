//! Conformance of the printed form to ASL.
//!
//! Every case is asserted against its text, so a change to the printed form
//! shows up in a diff, and handed to `aslref` to parse, which is what holds
//! the output to being ASL rather than merely ASL-shaped.
//!
//! One list, checked three ways, so a case cannot be added and left
//! unchecked.

use std::path::{Path, PathBuf};
use std::process::Command;

use semc::ir::{
    Assign, Binder, Binop, Block, Call, ConstraintKind, Effect, Expr, ExprKind, Field, If,
    IntConstraint, Let, LetTuple, Read, Residual, Stmt, Ty, Write,
};

/// A residual, the shape it is here to show, and the ASL it prints as.
struct Case {
    shape: &'static str,
    residual: Residual,
    printed: &'static str,
}

fn cases() -> Vec<Case> {
    vec![
        Case {
            shape: "the ordinary run of decode, compute, write back",
            residual: adcs(),
            printed: ADCS,
        },
        Case {
            shape: "arms that decide a value and nothing else",
            residual: chosen(),
            printed: CHOSEN,
        },
        Case {
            shape: "an arm that departs, and one that works before deciding",
            residual: guarded(),
            printed: GUARDED,
        },
        Case {
            shape: "arms with nothing in them, in both directions",
            residual: empty(),
            printed: EMPTY,
        },
    ]
}

#[test]
fn test_prints_as_asl() {
    for case in cases() {
        assert_eq!(case.residual.to_string(), case.printed, "{}", case.shape);
    }
}

#[test]
fn test_round_trips_through_json() {
    for case in cases() {
        let json = serde_json::to_string(&case.residual).expect("serializes");
        let back: Residual = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, case.residual, "{}", case.shape);
    }
}

#[test]
fn test_the_reference_parses_what_the_printer_writes() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    for case in cases() {
        let path = dir.join(format!("{}.asl", case.residual.encoding));
        std::fs::write(&path, case.printed).expect("writing the residual");
        let output = parses(&path);
        assert!(
            output.status.success(),
            "aslref rejected {}:\n{}\n{}",
            case.shape,
            case.printed,
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

#[test]
fn test_the_parse_check_is_not_vacuous() {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("not-asl.asl");
    std::fs::write(&path, "func E()\nbegin\n    let x = X-1{32}(d);\nend;\n")
        .expect("writing the file");
    assert!(
        !parses(&path).status.success(),
        "an overload-mangled name should not parse"
    );
}

// Type checking would need the bundle in scope, so this asks only that the
// text is a program in Arm's language.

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

fn parses(path: &Path) -> std::process::Output {
    Command::new(aslref())
        .args(["--no-exec", "--no-type-check"])
        .arg(path)
        .output()
        .expect("running aslref")
}

// The cases.

/// A register number, as the reference infers it.
fn index() -> Ty {
    Ty::Int(ConstraintKind::range(0, 31))
}

fn word() -> Ty {
    Ty::Bits(32)
}

/// Reading a general register, which the reference spells as a call.
fn read_register(number: &str) -> Expr {
    let args = vec![Expr::var(number, index())];
    Expr::call(word(), Call::with_params("X", Effect::ReadOnly, [32], args))
}

/// Binding a register number out of an encoding field.
fn decode(number: &str, field: &str) -> Stmt {
    let args = vec![Expr::var(field, Ty::Bits(5))];
    Stmt::Let(Let {
        name: number.to_string(),
        ty: index(),
        value: Expr::call(index(), Call::with_params("UInt", Effect::Pure, [5], args)),
    })
}

/// `number == 31`, the test the stack pointer hides behind.
fn is_stack_pointer(number: &str) -> Expr {
    let index = Expr::var(number, index());
    Expr::binop(Ty::Bool, Binop::Eq, index, Expr::int(31))
}

fn stack_pointer() -> Expr {
    Expr::call(
        word(),
        Call::with_params("SP", Effect::ReadOnly, [32], vec![]),
    )
}

/// Three free fields, two register reads, a helper returning a pair, a
/// register write and a flag write.
fn adcs() -> Residual {
    let carry = Expr::new(
        Ty::Bits(1),
        ExprKind::Read(Read {
            state: "PSTATE".to_string(),
            fields: vec!["C".to_string()],
        }),
    );
    let args = vec![read_register("n"), read_register("m"), carry];
    let add = Call::with_params("AddWithCarry", Effect::Pure, [32], args);
    Residual {
        encoding: "ADCS_32_addsub_carry".to_string(),
        function: "instr_adcs".to_string(),
        params: vec![
            Field::new("Rm", Ty::Bits(5)),
            Field::new("Rn", Ty::Bits(5)),
            Field::new("Rd", Ty::Bits(5)),
        ],
        body: Block::plain(vec![
            decode("d", "Rd"),
            decode("n", "Rn"),
            decode("m", "Rm"),
            Stmt::LetTuple(LetTuple {
                binders: vec![
                    Binder::Bind(Field::new("result", word())),
                    Binder::Bind(Field::new("nzcv", Ty::Bits(4))),
                ],
                value: Expr::call(Ty::Tuple(vec![word(), Ty::Bits(4)]), add),
            }),
            Stmt::Assign(Assign::new(
                "X",
                [32],
                vec![Expr::var("d", index())],
                Expr::var("result", word()),
            )),
            Stmt::Write(Write {
                state: "PSTATE".to_string(),
                fields: ["N", "Z", "C", "V"].map(str::to_string).to_vec(),
                value: Expr::var("nzcv", Ty::Bits(4)),
            }),
        ]),
    }
}

const ADCS: &str = "\
// ADCS_32_addsub_carry from instr_adcs
func ADCS_32_addsub_carry(Rm: bits(5), Rn: bits(5), Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let n : integer{0..31} = UInt{5}(Rn);
    let m : integer{0..31} = UInt{5}(Rm);
    let (result, nzcv) = AddWithCarry{32}(X{32}(n), X{32}(m), PSTATE.[C]);
    X{32}(d) = result;
    PSTATE.[N, Z, C, V] = nzcv;
end;
";

/// Conditionals whose arms are bare values. The second binds a pair, and its
/// operand size carries a constraint union rather than a range.
fn chosen() -> Residual {
    let one = If::new(
        vec![Field::new("operand", word())],
        is_stack_pointer("d"),
        Block::yielding(vec![], vec![stack_pointer()]),
        Block::yielding(vec![], vec![read_register("d")]),
    )
    .expect("one value per bound name");
    let sizes = ConstraintKind::WellConstrained(vec![
        IntConstraint::Exact(32.into()),
        IntConstraint::Exact(64.into()),
    ]);
    let two = If::new(
        vec![
            Field::new("datasize", Ty::Int(sizes)),
            Field::new("top", Ty::Bits(1)),
        ],
        is_stack_pointer("d"),
        Block::yielding(
            vec![],
            vec![Expr::int(32), Expr::bits(0u32, 1).expect("fits")],
        ),
        Block::yielding(
            vec![],
            vec![Expr::int(64), Expr::bits(1u32, 1).expect("fits")],
        ),
    )
    .expect("one value per bound name");
    Residual {
        encoding: "CHOSEN".to_string(),
        function: "instr_chosen".to_string(),
        params: vec![Field::new("Rd", Ty::Bits(5))],
        body: Block::plain(vec![decode("d", "Rd"), Stmt::If(one), Stmt::If(two)]),
    }
}

const CHOSEN: &str = "\
// CHOSEN from instr_chosen
func CHOSEN(Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let operand : bits(32) = if (d == 31) then SP{32}() else X{32}(d);
    let (datasize, top) = if (d == 31) then (32, '0') else (64, '1');
end;
";

/// A conditional an arm of which departs, and one an arm of which carries a
/// statement as well as the value it decides.
fn guarded() -> Residual {
    let undefined = Expr::new(
        Ty::Named("DecodeType".to_string()),
        ExprKind::Label("Decode_UNDEF".to_string()),
    );
    let reject = If::new(
        vec![],
        Expr::binop(
            Ty::Bool,
            Binop::Eq,
            Expr::var("imm3", Ty::Bits(3)),
            Expr::bits(7u32, 3).expect("fits"),
        ),
        Block::halting(vec![Stmt::Call(Call::new(
            "EndOfDecode",
            Effect::Unrestricted,
            vec![undefined],
        ))]),
        Block::plain(vec![]),
    )
    .expect("no bound names");
    let check = Stmt::Call(Call::new("CheckSPAlignment", Effect::Unrestricted, vec![]));
    let checked = If::new(
        vec![Field::new("operand", word())],
        is_stack_pointer("n"),
        Block::yielding(vec![check], vec![stack_pointer()]),
        Block::yielding(vec![], vec![read_register("n")]),
    )
    .expect("one value per bound name");
    Residual {
        encoding: "GUARDED".to_string(),
        function: "instr_guarded".to_string(),
        params: vec![
            Field::new("imm3", Ty::Bits(3)),
            Field::new("Rn", Ty::Bits(5)),
        ],
        body: Block::plain(vec![Stmt::If(reject), decode("n", "Rn"), Stmt::If(checked)]),
    }
}

const GUARDED: &str = "\
// GUARDED from instr_guarded
func GUARDED(imm3: bits(3), Rn: bits(5))
begin
    if (imm3 == '111') then
        EndOfDecode(Decode_UNDEF);
    end;
    let n : integer{0..31} = UInt{5}(Rn);
    var operand : bits(32);
    if (n == 31) then
        CheckSPAlignment();
        operand = SP{32}();
    else
        operand = X{32}(n);
    end;
end;
";

/// Conditionals whose arms decide nothing, in both directions.
fn empty() -> Residual {
    let effect = Stmt::Call(Call::new("CheckSPAlignment", Effect::Unrestricted, vec![]));
    let conditional = |then: Block, otherwise: Block| {
        Stmt::If(
            If::new(vec![], Expr::var("c", Ty::Bool), then, otherwise)
                .expect("neither arm decides anything"),
        )
    };
    Residual {
        encoding: "EMPTY".to_string(),
        function: "instr_empty".to_string(),
        params: vec![],
        body: Block::plain(vec![
            conditional(Block::plain(vec![effect.clone()]), Block::plain(vec![])),
            conditional(Block::plain(vec![]), Block::plain(vec![effect])),
        ]),
    }
}

const EMPTY: &str = "\
// EMPTY from instr_empty
func EMPTY()
begin
    if c then
        CheckSPAlignment();
    end;
    if c then
        pass;
    else
        CheckSPAlignment();
    end;
end;
";
