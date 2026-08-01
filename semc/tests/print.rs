//! Conformance tests of semantics IR serialization and printing as ASL.

use std::path::{Path, PathBuf};
use std::process::Command;

use semc::ir::{
    Assign, Binder, Binop, Block, Call, ConstraintKind, Effect, Expr, ExprKind, Field, FuncName,
    If, IntConstraint, Let, LetTuple, Read, Semantics, Stmt, Ty, Write,
};

/// One encoding's semantics, the shape it is here to show, and its ASL.
struct Case {
    shape: &'static str,
    semantics: Semantics,
    printed: &'static str,
}

fn cases() -> Vec<Case> {
    vec![adcs(), chosen(), guarded(), empty()]
}

#[test]
fn test_prints_as_asl() {
    for case in cases() {
        assert_eq!(case.semantics.to_string(), case.printed, "{}", case.shape);
    }
}

#[test]
fn test_json_round_trip() {
    for case in cases() {
        let json = serde_json::to_string(&case.semantics).expect("serializes");
        let back: Semantics = serde_json::from_str(&json).expect("deserializes");
        assert_eq!(back, case.semantics, "{}", case.shape);
    }
}

#[test]
fn test_print_parses_as_asl() {
    for case in cases() {
        parse(&case.semantics.encoding, case.printed).unwrap_or_else(|diagnostics| {
            panic!(
                "aslref rejected {}:\n{}\n{diagnostics}",
                case.shape, case.printed
            )
        });
    }
}

#[test]
fn test_parse_check_catches_errors() {
    let mangled = "func E()\nbegin\n    let x = X-1{32}(d);\nend;\n";
    assert!(
        parse("not-asl", mangled).is_err(),
        "an overload-mangled name should not parse"
    );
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

/// Parse the ASL source with `aslref`, returning diagnostics on error.
fn parse(name: &str, source: &str) -> Result<(), String> {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.asl"));
    std::fs::write(&path, source).expect("writing the source");
    let output = Command::new(aslref())
        .args(["--no-exec", "--no-type-check"])
        .arg(&path)
        .output()
        .expect("running aslref");
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).into_owned())
}

// Shared helpers for building semantics IR test cases.

/// A register number, at the type ASL infers for it.
fn index() -> Ty {
    Ty::Int(ConstraintKind::range(0, 31))
}

fn word() -> Ty {
    Ty::Bits(32)
}

/// Reading a general register, which ASL spells as a call to an accessor.
fn read_register(number: &str) -> Expr {
    let args = vec![Expr::var(number, index())];
    let getter = FuncName::overloaded("X", 1);
    Expr::call(
        word(),
        Call::with_params(getter, Effect::ReadOnly, [32], args),
    )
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

// Test cases: semantics IR and expected ASL output.

fn adcs() -> Case {
    let carry = Expr::new(
        Ty::Bits(1),
        ExprKind::Read(Read {
            state: "PSTATE".to_string(),
            fields: vec!["C".to_string()],
        }),
    );
    let args = vec![read_register("n"), read_register("m"), carry];
    let add = Call::with_params("AddWithCarry", Effect::Pure, [32], args);
    let semantics = Semantics {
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
                FuncName::overloaded("X", 2),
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
    };
    Case {
        shape: "the ordinary run: decode, a helper returning a pair, \
                a register write and a flag write",
        semantics,
        printed: "\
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
",
    }
}

fn chosen() -> Case {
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
    let semantics = Semantics {
        encoding: "CHOSEN".to_string(),
        function: "instr_chosen".to_string(),
        params: vec![Field::new("Rd", Ty::Bits(5))],
        body: Block::plain(vec![decode("d", "Rd"), Stmt::If(one), Stmt::If(two)]),
    };
    Case {
        shape: "arms that yield a value and nothing else, singly and as a pair",
        semantics,
        printed: "\
// CHOSEN from instr_chosen
func CHOSEN(Rd: bits(5))
begin
    let d : integer{0..31} = UInt{5}(Rd);
    let operand : bits(32) = if (d == 31) then SP{32}() else X{32}(d);
    let (datasize, top) = if (d == 31) then (32, '0') else (64, '1');
end;
",
    }
}

fn guarded() -> Case {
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
    let semantics = Semantics {
        encoding: "GUARDED".to_string(),
        function: "instr_guarded".to_string(),
        params: vec![
            Field::new("imm3", Ty::Bits(3)),
            Field::new("Rn", Ty::Bits(5)),
        ],
        body: Block::plain(vec![Stmt::If(reject), decode("n", "Rn"), Stmt::If(checked)]),
    };
    Case {
        shape: "an arm that halts, and one that works before it yields",
        semantics,
        printed: "\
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
",
    }
}

fn empty() -> Case {
    let effect = Stmt::Call(Call::new("CheckSPAlignment", Effect::Unrestricted, vec![]));
    let conditional = |then: Block, otherwise: Block| {
        Stmt::If(
            If::new(vec![], Expr::var("c", Ty::Bool), then, otherwise)
                .expect("neither arm yields anything"),
        )
    };
    let semantics = Semantics {
        encoding: "EMPTY".to_string(),
        function: "instr_empty".to_string(),
        params: vec![],
        body: Block::plain(vec![
            conditional(Block::plain(vec![effect.clone()]), Block::plain(vec![])),
            conditional(Block::plain(vec![]), Block::plain(vec![effect])),
        ]),
    };
    Case {
        shape: "arms with nothing in them, in both directions",
        semantics,
        printed: "\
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
",
    }
}
