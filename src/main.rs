use bidsl::bi::{
    Ctx, CtxParam, Decl, DeclEnum, DeclMapping, DeclStruct, Dir, Expr, Field, FieldValue,
    MappingParam, Program, Stmt, StmtAssign, StmtCall, Type, Value, ValueField, ValueStruct,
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
                    dir: Dir::Backward,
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
            // Assembly IR
            Decl::Struct(DeclStruct {
                name: "SubExt".into(),
                fields: vec![
                    Field {
                        name: "sf".into(),
                        ty: Type::Named("Size".into()),
                    },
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
            // Codec
            Decl::Mapping(DeclMapping {
                name: "codec_sub_ext".into(),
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
                                ValueField {
                                    name: "rd".into(),
                                    value: None,
                                },
                                ValueField {
                                    name: "rn".into(),
                                    value: None,
                                },
                                ValueField {
                                    name: "rm".into(),
                                    value: None,
                                },
                                ValueField {
                                    name: "extend".into(),
                                    value: None,
                                },
                                ValueField {
                                    name: "amount".into(),
                                    value: None,
                                },
                            ],
                        }),
                    }),
                    // rd <-> encdec_reg(size: Size::X) <-> rd_enc;
                    Stmt::Call(StmtCall {
                        left: Value::Var("rd".into()),
                        func: "encdec_reg".into(),
                        context: vec![Ctx {
                            dir: Dir::Bidirectional,
                            name: "size".into(),
                            value: Expr::Variant("Size".into(), "X".into()),
                        }],
                        right: Value::Var("rd_enc".into()),
                    }),
                    // rn <-> encdec_reg(size: Size::X) <-> rn_enc;
                    Stmt::Call(StmtCall {
                        left: Value::Var("rn".into()),
                        func: "encdec_reg".into(),
                        context: vec![Ctx {
                            dir: Dir::Bidirectional,
                            name: "size".into(),
                            value: Expr::Variant("Size".into(), "X".into()),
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
                    // ExtendSize { extend, size: rm_size } <-> encdec_extend_size(back rd: rd_enc, back rn: rn_enc) <-> option;
                    Stmt::Call(StmtCall {
                        left: Value::Struct(ValueStruct {
                            name: "ExtendSize".into(),
                            fields: vec![
                                ValueField {
                                    name: "extend".into(),
                                    value: None,
                                },
                                ValueField {
                                    name: "size".into(),
                                    value: Some(FieldValue::Var("rm_size".into())),
                                },
                            ],
                        }),
                        func: "encdec_extend_size".into(),
                        context: vec![
                            Ctx {
                                dir: Dir::Backward,
                                name: "rd".into(),
                                value: Expr::Var("rd_enc".into()),
                            },
                            Ctx {
                                dir: Dir::Backward,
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
                                ValueField {
                                    name: "option".into(),
                                    value: None,
                                },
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
    let program = example();
    print!("{program}");
}
