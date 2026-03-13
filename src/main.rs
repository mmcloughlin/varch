use bidsl::bi::{
    CtxParam, Decl, DeclEnum, DeclMapping, DeclStruct, Dir, Expr, Field, FieldValue, MappingParam,
    Program, Stmt, StmtAssign, Type, Value, ValueField, ValueStruct,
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
        ],
    }
}

fn main() {
    let program = example();
    print!("{program}");

    let uni_program = bidsl::linearize::linearize(&program);
    println!();
    print!("{uni_program}");
}
