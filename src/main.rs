use bidsl::ast::{Decl, DeclEnum, DeclStruct, Field, Program, Type};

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
        ],
    }
}

fn main() {
    let program = example();
    print!("{program}");
}
