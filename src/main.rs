use clap::Parser;

#[derive(Parser)]
struct Args {
    /// Base output path (extensions are added automatically)
    output: String,
    /// Write bidirectional mapping output (<output>.bi)
    #[arg(long)]
    bi: bool,
    /// Write unidirectional function output (<output>.uni)
    #[arg(long)]
    uni: bool,
    /// Write generated Rust output (<output>.rs)
    #[arg(long)]
    rs: bool,
}

use bidsl::bi::{
    BinOp, Ctx, CtxParam, Decl, DeclEnum, DeclMapping, DeclStruct, Dir, Expr, ExprBinary, Field,
    FieldValue, MatchArm, MatchCase, MappingParam, Program, Stmt, StmtAssign, StmtCall, StmtMatch,
    Type, Value, ValueField, ValueStruct, Variant,
};

fn example() -> Program {
    Program {
        decls: vec![
            Decl::Enum(DeclEnum {
                name: "Size".into(),
                variants: vec!["W".into(), "X".into()],
            }),
            Decl::Struct(DeclStruct {
                name: "Reg".into(),
                fields: vec![
                    Field {
                        name: "size".into(),
                        ty: Type::Named("Size".into()),
                    },
                    Field {
                        name: "index".into(),
                        ty: Type::Bits(5),
                    },
                ],
            }),
            Decl::Enum(DeclEnum {
                name: "ExtendType".into(),
                variants: vec![
                    "UXTB".into(),
                    "UXTH".into(),
                    "UXTW".into(),
                    "LSL".into(),
                    "UXTX".into(),
                    "SXTB".into(),
                    "SXTH".into(),
                    "SXTW".into(),
                    "SXTX".into(),
                ],
            }),
            Decl::Struct(DeclStruct {
                name: "ExtendSize".into(),
                fields: vec![
                    Field {
                        name: "extend".into(),
                        ty: Type::Named("ExtendType".into()),
                    },
                    Field {
                        name: "size".into(),
                        ty: Type::Named("Size".into()),
                    },
                ],
            }),
            // Helper: encdec_reg
            Decl::Mapping(DeclMapping {
                name: "encdec_reg".into(),
                left: MappingParam {
                    name: "reg".into(),
                    ty: Type::Named("Reg".into()),
                },
                right: MappingParam {
                    name: "r".into(),
                    ty: Type::Bits(5),
                },
                context: vec![CtxParam {
                    dir: Some(Dir::Backward),
                    name: "size".into(),
                    ty: Type::Named("Size".into()),
                }],
                body: vec![Stmt::Assign(StmtAssign {
                    left: Value::Var("reg".into()),
                    right: Value::Struct(ValueStruct {
                        name: "Reg".into(),
                        fields: vec![
                            ValueField {
                                name: "index".into(),
                                value: Some(FieldValue::Var("r".into())),
                            },
                            ValueField {
                                name: "size".into(),
                                value: Some(FieldValue::Default(Expr::Var("size".into()))),
                            },
                        ],
                    }),
                })],
            }),
            // Helper: encdec_reg_index
            Decl::Mapping(DeclMapping {
                name: "encdec_reg_index".into(),
                left: MappingParam {
                    name: "index".into(),
                    ty: Type::Bits(5),
                },
                right: MappingParam {
                    name: "r".into(),
                    ty: Type::Bits(5),
                },
                context: vec![],
                body: vec![Stmt::Assign(StmtAssign {
                    left: Value::Var("index".into()),
                    right: Value::Var("r".into()),
                })],
            }),
            // Helper: encdec_extend_size
            Decl::Mapping(DeclMapping {
                name: "encdec_extend_size".into(),
                left: MappingParam {
                    name: "ext_size".into(),
                    ty: Type::Named("ExtendSize".into()),
                },
                right: MappingParam {
                    name: "option".into(),
                    ty: Type::Bits(3),
                },
                context: vec![
                    CtxParam {
                        dir: Some(Dir::Backward),
                        name: "rd".into(),
                        ty: Type::Bits(5),
                    },
                    CtxParam {
                        dir: Some(Dir::Backward),
                        name: "rn".into(),
                        ty: Type::Bits(5),
                    },
                ],
                body: vec![Stmt::Match(StmtMatch {
                    left: Value::Var("ext_size".into()),
                    right: Value::Var("option".into()),
                    cases: vec![
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "UXTB".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b000".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "UXTH".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b001".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "UXTW".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b010".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "LSL".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "X".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm {
                                value: Value::Lit("0b011".into()),
                                guard: Some(Expr::Binary(Box::new(ExprBinary {
                                    op: BinOp::Or,
                                    left: Expr::Binary(Box::new(ExprBinary {
                                        op: BinOp::Eq,
                                        left: Expr::Var("rd".into()),
                                        right: Expr::Lit("0b11111".into()),
                                    })),
                                    right: Expr::Binary(Box::new(ExprBinary {
                                        op: BinOp::Eq,
                                        left: Expr::Var("rn".into()),
                                        right: Expr::Lit("0b11111".into()),
                                    })),
                                }))),
                            },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "UXTX".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "X".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b011".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "SXTB".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b100".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "SXTH".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b101".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "SXTW".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "W".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b110".into()), guard: None },
                        },
                        MatchCase {
                            left: MatchArm {
                                value: Value::Struct(ValueStruct {
                                    name: "ExtendSize".into(),
                                    fields: vec![
                                        ValueField { name: "extend".into(), value: Some(FieldValue::Variant(Variant { enum_name: "ExtendType".into(), variant: "SXTX".into() })) },
                                        ValueField { name: "size".into(), value: Some(FieldValue::Variant(Variant { enum_name: "Size".into(), variant: "X".into() })) },
                                    ],
                                }),
                                guard: None,
                            },
                            right: MatchArm { value: Value::Lit("0b111".into()), guard: None },
                        },
                    ],
                })],
            }),
            // Assembly IR
            Decl::Struct(DeclStruct {
                name: "SubExt".into(),
                fields: vec![
                    Field {
                        name: "rd".into(),
                        ty: Type::Named("Reg".into()),
                    },
                    Field {
                        name: "rn".into(),
                        ty: Type::Named("Reg".into()),
                    },
                    Field {
                        name: "rm".into(),
                        ty: Type::Named("Reg".into()),
                    },
                    Field {
                        name: "extend".into(),
                        ty: Type::Named("ExtendType".into()),
                    },
                    Field {
                        name: "amount".into(),
                        ty: Type::Bits(3),
                    },
                ],
            }),
            // Encoding Fields
            Decl::Struct(DeclStruct {
                name: "EncSubExt".into(),
                fields: vec![
                    Field {
                        name: "rm".into(),
                        ty: Type::Bits(5),
                    },
                    Field {
                        name: "option".into(),
                        ty: Type::Bits(3),
                    },
                    Field {
                        name: "imm3".into(),
                        ty: Type::Bits(3),
                    },
                    Field {
                        name: "rn".into(),
                        ty: Type::Bits(5),
                    },
                    Field {
                        name: "rd".into(),
                        ty: Type::Bits(5),
                    },
                ],
            }),
            // Codec: Assembly to Encoding Fields
            Decl::Mapping(DeclMapping {
                name: "encdec_sub_ext".into(),
                left: MappingParam {
                    name: "asm".into(),
                    ty: Type::Named("SubExt".into()),
                },
                right: MappingParam {
                    name: "enc".into(),
                    ty: Type::Named("EncSubExt".into()),
                },
                context: vec![],
                body: vec![
                    // asm <-> SubExt { rd, rn, rm, extend, amount };
                    Stmt::Assign(StmtAssign {
                        left: Value::Var("asm".into()),
                        right: Value::Struct(ValueStruct {
                            name: "SubExt".into(),
                            fields: vec![
                                ValueField { name: "rd".into(), value: None },
                                ValueField { name: "rn".into(), value: None },
                                ValueField { name: "rm".into(), value: None },
                                ValueField { name: "extend".into(), value: None },
                                ValueField { name: "amount".into(), value: None },
                            ],
                        }),
                    }),
                    // rd <-> encdec_reg(back size: X) <-> rd_enc;
                    Stmt::Call(StmtCall {
                        left: Value::Var("rd".into()),
                        func: "encdec_reg".into(),
                        context: vec![Ctx {
                            dir: Some(Dir::Backward),
                            name: "size".into(),
                            value: Expr::Variant(Variant { enum_name: "Size".into(), variant: "X".into() }),
                        }],
                        right: Value::Var("rd_enc".into()),
                    }),
                    // rn <-> encdec_reg(back size: X) <-> rn_enc;
                    Stmt::Call(StmtCall {
                        left: Value::Var("rn".into()),
                        func: "encdec_reg".into(),
                        context: vec![Ctx {
                            dir: Some(Dir::Backward),
                            name: "size".into(),
                            value: Expr::Variant(Variant { enum_name: "Size".into(), variant: "X".into() }),
                        }],
                        right: Value::Var("rn_enc".into()),
                    }),
                    // rm <-> Reg { size: rm_size, index: rm_index };
                    Stmt::Assign(StmtAssign {
                        left: Value::Var("rm".into()),
                        right: Value::Struct(ValueStruct {
                            name: "Reg".into(),
                            fields: vec![
                                ValueField {
                                    name: "size".into(),
                                    value: Some(FieldValue::Var("rm_size".into())),
                                },
                                ValueField {
                                    name: "index".into(),
                                    value: Some(FieldValue::Var("rm_index".into())),
                                },
                            ],
                        }),
                    }),
                    // rm_index <-> encdec_reg_index() <-> rm_enc;
                    Stmt::Call(StmtCall {
                        left: Value::Var("rm_index".into()),
                        func: "encdec_reg_index".into(),
                        context: vec![],
                        right: Value::Var("rm_enc".into()),
                    }),
                    // ExtendSize { extend, size: rm_size } <-> encdec_extend_size(back ...) <-> option;
                    Stmt::Call(StmtCall {
                        left: Value::Struct(ValueStruct {
                            name: "ExtendSize".into(),
                            fields: vec![
                                ValueField { name: "extend".into(), value: None },
                                ValueField {
                                    name: "size".into(),
                                    value: Some(FieldValue::Var("rm_size".into())),
                                },
                            ],
                        }),
                        func: "encdec_extend_size".into(),
                        context: vec![
                            Ctx {
                                dir: Some(Dir::Backward),
                                name: "rd".into(),
                                value: Expr::Var("rd_enc".into()),
                            },
                            Ctx {
                                dir: Some(Dir::Backward),
                                name: "rn".into(),
                                value: Expr::Var("rn_enc".into()),
                            },
                        ],
                        right: Value::Var("option".into()),
                    }),
                    // EncSubExt { rm: rm_enc, option, imm3: amount, rn: rn_enc, rd: rd_enc } <-> enc;
                    Stmt::Assign(StmtAssign {
                        left: Value::Struct(ValueStruct {
                            name: "EncSubExt".into(),
                            fields: vec![
                                ValueField {
                                    name: "rm".into(),
                                    value: Some(FieldValue::Var("rm_enc".into())),
                                },
                                ValueField { name: "option".into(), value: None },
                                ValueField {
                                    name: "imm3".into(),
                                    value: Some(FieldValue::Var("amount".into())),
                                },
                                ValueField {
                                    name: "rn".into(),
                                    value: Some(FieldValue::Var("rn_enc".into())),
                                },
                                ValueField {
                                    name: "rd".into(),
                                    value: Some(FieldValue::Var("rd_enc".into())),
                                },
                            ],
                        }),
                        right: Value::Var("enc".into()),
                    }),
                ],
            }),
        ],
    }
}

fn main() {
    let args = Args::parse();
    let base = &args.output;

    let program = example();
    if args.bi {
        let mut src = String::new();
        bidsl::print::Printer::new(&mut src).print_bi_program(&program).unwrap();
        std::fs::write(format!("{base}.bi"), src).unwrap();
    }

    let uni_program = bidsl::linearize::linearize(&program);
    if args.uni {
        let mut src = String::new();
        bidsl::print::Printer::new(&mut src).print_uni_program(&uni_program).unwrap();
        std::fs::write(format!("{base}.uni"), src).unwrap();
    }

    if args.rs {
        let mut rust_src = String::new();
        bidsl::generate::Generator::new(&mut rust_src)
            .generate(&uni_program)
            .unwrap();
        std::fs::write(format!("{base}.rs"), rust_src).unwrap();
    }
}
