//! Conformance tests of the Verus syntax tree's printed form.

use std::path::Path as FilePath;
use std::process::Command;

use semc::verus::{
    BinOp, Block, Else, Expr, ExprIf, ExprStruct, FieldValue, File, FnArg, Item, ItemEnum, ItemFn,
    Local, Pat, Path, PathSegment, Suffix, Type, UnOp,
};

/// Directory holding expected Verus output for each test case.
const EXPECTED_PATH: &str = "tests/data/verus/expected";

/// Definitions referenced by the test cases, included so the cases can compile.
const LIBRARY_SOURCE: &str = include_str!("data/verus/library.verus");

/// One tree and the shape it is here to show.
struct Case {
    name: &'static str,
    shape: &'static str,
    file: File,
}

/// The expected printed output for the named test case.
fn read_expected(name: &str) -> String {
    let path = FilePath::new(env!("CARGO_MANIFEST_DIR"))
        .join(EXPECTED_PATH)
        .join(format!("{name}.verus"));
    std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("reading {}: {err}", path.display()))
}

fn cases() -> Vec<Case> {
    vec![sdiv(), shift_type(), vocabulary()]
}

#[test]
fn test_prints_as_verus() {
    for case in cases() {
        let raw = case.file.to_string();
        let formatted = format(case.name, &raw).unwrap_or_else(|diagnostics| {
            panic!("verusfmt rejected {}:\n{raw}\n{diagnostics}", case.shape)
        });
        assert_eq!(formatted, read_expected(case.name), "{}", case.shape);
    }
}

#[test]
fn test_print_parses_as_verus() {
    for case in cases() {
        let source = read_expected(case.name);
        compile(case.name, &source).unwrap_or_else(|diagnostics| {
            panic!("verus rejected {}:\n{source}\n{diagnostics}", case.shape)
        });
    }
}

#[test]
fn test_compile_check_catches_errors() {
    let mangled = "verus! {\npub open spec fn e() -> int { 1 +  }\n} // verus!\n";
    assert!(
        compile("not_verus", mangled).is_err(),
        "an incomplete expression should not compile"
    );
}

#[test]
fn test_prints_exprs() {
    let cases: Vec<(&str, Expr, &str)> = vec![
        (
            "a comparison of comparisons",
            Expr::binary(
                BinOp::Eq,
                Expr::binary(BinOp::Lt, Expr::path("a"), Expr::path("b")),
                Expr::binary(BinOp::Gt, Expr::path("a"), Expr::path("b")),
            ),
            "(a < b) == (a > b)",
        ),
        (
            "a disjunction nested to the right",
            Expr::binary(
                BinOp::Or,
                Expr::path("a"),
                Expr::binary(BinOp::Or, Expr::path("b"), Expr::path("c")),
            ),
            "a || (b || c)",
        ),
        (
            "a sum under a product",
            Expr::binary(
                BinOp::Mul,
                Expr::binary(BinOp::Add, Expr::path("a"), Expr::path("b")),
                Expr::path("c"),
            ),
            "(a + b) * c",
        ),
        (
            "a product under a sum",
            Expr::binary(
                BinOp::Add,
                Expr::binary(BinOp::Mul, Expr::path("a"), Expr::path("b")),
                Expr::path("c"),
            ),
            "(a * b) + c",
        ),
        (
            "an implication nested to the left",
            Expr::binary(
                BinOp::Imply,
                Expr::binary(BinOp::Imply, Expr::path("a"), Expr::path("b")),
                Expr::path("c"),
            ),
            "(a ==> b) ==> c",
        ),
        (
            "an implication nested to the right",
            Expr::binary(
                BinOp::Imply,
                Expr::path("a"),
                Expr::binary(BinOp::Imply, Expr::path("b"), Expr::path("c")),
            ),
            "a ==> (b ==> c)",
        ),
        (
            "an equivalence nested to the left",
            Expr::binary(
                BinOp::Equiv,
                Expr::binary(BinOp::Equiv, Expr::path("a"), Expr::path("b")),
                Expr::path("c"),
            ),
            "(a <==> b) <==> c",
        ),
        (
            "a comparison under a negation",
            Expr::unary(
                UnOp::Not,
                Expr::binary(BinOp::Lt, Expr::path("a"), Expr::path("b")),
            ),
            "!(a < b)",
        ),
        (
            "a sum under a negation",
            Expr::unary(
                UnOp::Neg,
                Expr::binary(BinOp::Add, Expr::path("a"), Expr::path("b")),
            ),
            "-(a + b)",
        ),
        (
            "a sum under a method call",
            Expr::method(
                Expr::binary(BinOp::Add, Expr::path("a"), Expr::path("b")),
                "slice",
                [0, 8],
                Vec::new(),
            ),
            "(a + b).slice::<0, 8>()",
        ),
        (
            "a sum under a cast",
            Expr::cast(
                Expr::binary(BinOp::Add, Expr::path("a"), Expr::path("b")),
                Type::Nat,
            ),
            "(a + b) as nat",
        ),
        (
            "the boolean literals",
            Expr::binary(BinOp::Equiv, Expr::bool(true), Expr::bool(false)),
            "true <==> false",
        ),
        (
            "a struct literal under a comparison",
            Expr::binary(
                BinOp::Eq,
                Expr::path("old"),
                Expr::Struct(ExprStruct {
                    path: Path::plain("Pstate"),
                    fields: vec![FieldValue::shorthand("n")],
                    rest: None,
                }),
            ),
            "old == (Pstate { n })",
        ),
        (
            "a one-element tuple",
            Expr::Tuple(vec![Expr::path("a")]),
            "(a,)",
        ),
        (
            "a two-element tuple",
            Expr::Tuple(vec![Expr::path("a"), Expr::path("b")]),
            "(a, b)",
        ),
    ];
    for (shape, expr, printed) in cases {
        assert_eq!(expr.to_string(), printed, "{shape}");
    }
}

/// Compile the source with `verus`, returning diagnostics on error.
fn compile(name: &str, source: &str) -> Result<(), String> {
    let path = FilePath::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}.rs"));
    std::fs::write(&path, format!("{source}\n{LIBRARY_SOURCE}")).expect("writing the source");
    let output = Command::new("verus")
        .args(["--crate-type=lib", "--no-verify"])
        .arg(&path)
        .output()
        .expect("running verus");
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).into_owned())
}

/// Format source with `verusfmt`, returning diagnostics on error.
fn format(name: &str, source: &str) -> Result<String, String> {
    let path = FilePath::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}_fmt.rs"));
    std::fs::write(&path, source).expect("writing the source");
    let output = Command::new("verusfmt")
        .arg(&path)
        .output()
        .expect("running verusfmt");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned());
    }
    Ok(std::fs::read_to_string(&path).expect("reading the formatted source"))
}

// Shared helpers for building syntax tree test cases.

fn bits(width: u64) -> Type {
    Type::Path(Path::generic("Bits", [width]))
}

/// A path of two segments, such as an enumeration's variant.
fn qualified(first: &str, second: &str) -> Expr {
    Expr::Path(Path {
        segments: vec![PathSegment::plain(first), PathSegment::plain(second)],
    })
}

fn execution(outcome: &str) -> Expr {
    Expr::Struct(ExprStruct {
        path: Path::plain("Execution"),
        fields: vec![
            FieldValue::shorthand("state"),
            FieldValue::new("outcome", qualified("Outcome", outcome)),
        ],
        rest: None,
    })
}

/// The magnitude of one operand divided by the magnitude of the other.
fn quotient() -> Expr {
    Expr::call(
        Path::plain("divrm"),
        vec![
            Expr::call(Path::plain("abs"), vec![Expr::path("dividend")]),
            Expr::call(Path::plain("abs"), vec![Expr::path("divisor")]),
        ],
    )
}

/// The test that the local `name` holds a negative value.
fn negative(name: &str) -> Expr {
    Expr::binary(BinOp::Lt, Expr::path(name), Expr::int(0))
}

/// A register field read as an index.
fn index(field: &str) -> Expr {
    Expr::method(Expr::path(field), "uint", [], Vec::new())
}

/// A general register read as a signed word.
fn read(register: &str) -> Expr {
    Expr::method(
        Expr::method(Expr::path("state"), "x", [32], vec![Expr::path(register)]),
        "sint",
        [],
        Vec::new(),
    )
}

/// A signed division, where a case chain and a guarded operator both arise.
fn sdiv() -> Case {
    let same_sign = ExprIf {
        cond: Box::new(Expr::binary(
            BinOp::Eq,
            negative("dividend"),
            negative("divisor"),
        )),
        then_branch: Block::value(quotient()),
        else_branch: Box::new(Else::Block(Block::value(Expr::unary(
            UnOp::Neg,
            quotient(),
        )))),
    };
    let result = Expr::conditional(
        Expr::binary(BinOp::Eq, Expr::path("divisor"), Expr::int(0)),
        Block::value(Expr::suffixed(0, Suffix::Int)),
        Else::If(same_sign),
    );
    let write = Expr::method(
        Expr::path("state"),
        "set_x",
        [32],
        vec![
            Expr::path("d"),
            Expr::call(
                Path {
                    segments: vec![
                        PathSegment::generic("Bits", [32]),
                        PathSegment::generic("int_slice", [0]),
                    ],
                },
                vec![Expr::path("result")],
            ),
        ],
    );
    Case {
        name: "sdiv",
        shape: "a signed division",
        file: File {
            doc: vec!["Specifications derived from Arm's pseudocode.".to_string()],
            uses: vec!["vstd::prelude::*".to_string()],
            items: vec![Item::Fn(ItemFn {
                doc: vec!["Signed divide.".to_string()],
                ident: "SDIV_32_dp_2src".to_string(),
                inputs: vec![
                    FnArg {
                        ident: "state".to_string(),
                        ty: Type::named("Machine"),
                    },
                    FnArg {
                        ident: "Rm".to_string(),
                        ty: bits(5),
                    },
                    FnArg {
                        ident: "Rn".to_string(),
                        ty: bits(5),
                    },
                    FnArg {
                        ident: "Rd".to_string(),
                        ty: bits(5),
                    },
                ],
                output: Type::named("Execution"),
                body: Block::new(
                    vec![
                        Local::bind("d", index("Rd")),
                        Local::bind("n", index("Rn")),
                        Local::bind("m", index("Rm")),
                        Local::bind("dividend", read("n")),
                        Local::bind("divisor", read("m")),
                        Local::bind("result", result),
                        Local::bind("state", write),
                    ],
                    execution("Retired"),
                ),
            })],
        },
    }
}

/// An enumeration a residual's types name.
fn shift_type() -> Case {
    Case {
        name: "shift_type",
        shape: "a shift type",
        file: File {
            doc: Vec::new(),
            uses: vec!["vstd::prelude::*".to_string()],
            items: vec![Item::Enum(ItemEnum {
                doc: vec![
                    "How a register operand is shifted.".to_string(),
                    String::new(),
                    "Decoded from the two bits that name it.".to_string(),
                ],
                ident: "ShiftType".to_string(),
                variants: ["Lsl", "Lsr", "Asr", "Ror"].map(str::to_string).to_vec(),
            })],
        },
    }
}

/// Every node the encodings above leave out.
fn vocabulary() -> Case {
    let pstate = Expr::Struct(ExprStruct {
        path: Path::plain("Pstate"),
        fields: ["n", "z", "c"]
            .into_iter()
            .map(|member| FieldValue::new(member, Expr::path("flag")))
            .chain([FieldValue::new("v", Expr::path("old"))])
            .collect(),
        rest: None,
    });
    let ok = Expr::binary(
        BinOp::Imply,
        Expr::binary(
            BinOp::Or,
            Expr::binary(
                BinOp::And,
                Expr::path("sf"),
                Expr::unary(
                    UnOp::Not,
                    Expr::method(Expr::path("old"), "is_zero", [], Vec::new()),
                ),
            ),
            Expr::binary(BinOp::Ne, Expr::path("sum"), Expr::int(0)),
        ),
        Expr::binary(
            BinOp::Equiv,
            Expr::binary(BinOp::Ge, Expr::path("k"), Expr::suffixed(4, Suffix::Nat)),
            Expr::binary(BinOp::Gt, Expr::path("wide"), Expr::int(0)),
        ),
    );
    let sum = Expr::binary(
        BinOp::Sub,
        Expr::binary(
            BinOp::Mul,
            Expr::binary(BinOp::Add, Expr::path("w"), Expr::path("wide")),
            Expr::suffixed(2, Suffix::Int),
        ),
        Expr::suffixed(1, Suffix::Int),
    );
    // The shape an unreachable arm takes: a claim that never holds.
    let unreachable = Expr::asserted(Expr::bool(false), Expr::Arbitrary);
    let flag = Expr::conditional(
        Expr::path("ok"),
        Block::value(Expr::call(
            Path {
                segments: vec![
                    PathSegment::generic("Bits", [1]),
                    PathSegment::plain("zeros"),
                ],
            },
            Vec::new(),
        )),
        Else::Block(Block::value(unreachable)),
    );
    let state = Expr::Struct(ExprStruct {
        path: Path::plain("Machine"),
        fields: vec![FieldValue::new("pstate", pstate)],
        rest: Some(Box::new(Expr::path("state"))),
    });
    Case {
        name: "vocabulary",
        shape: "the rest of the vocabulary",
        file: File {
            doc: Vec::new(),
            uses: Vec::new(),
            items: vec![Item::Fn(ItemFn {
                doc: Vec::new(),
                ident: "vocabulary".to_string(),
                inputs: vec![
                    FnArg {
                        ident: "state".to_string(),
                        ty: Type::named("Machine"),
                    },
                    FnArg {
                        ident: "sf".to_string(),
                        ty: Type::Bool,
                    },
                    FnArg {
                        ident: "w".to_string(),
                        ty: Type::Int,
                    },
                    FnArg {
                        ident: "k".to_string(),
                        ty: Type::Nat,
                    },
                    FnArg {
                        ident: "imm".to_string(),
                        ty: bits(12),
                    },
                ],
                output: Type::named("Execution"),
                body: Block::new(
                    vec![
                        Local {
                            pat: Pat::Tuple(vec![Pat::Ident("a".to_string()), Pat::Wild]),
                            value: Expr::Tuple(vec![
                                Expr::method(Expr::path("imm"), "uint", [], Vec::new()),
                                Expr::path("sf"),
                            ]),
                        },
                        Local::bind(
                            "old",
                            Expr::field(Expr::field(Expr::path("state"), "pstate"), "n"),
                        ),
                        Local::bind(
                            "wide",
                            Expr::asserted(
                                Expr::binary(BinOp::Le, Expr::path("a"), Expr::int(4)),
                                Expr::cast(Expr::path("a"), Type::Int),
                            ),
                        ),
                        Local::bind("sum", sum),
                        Local::bind("ok", ok),
                        Local::bind("flag", flag),
                        Local::bind("state", state),
                    ],
                    execution("Undefined"),
                ),
            })],
        },
    }
}
