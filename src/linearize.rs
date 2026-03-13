use crate::{bi, uni};

pub fn linearize(program: &bi::Program) -> uni::Program {
    let mut decls = Vec::new();
    for decl in &program.decls {
        match decl {
            bi::Decl::Struct(decl_struct) => decls.push(uni::Decl::Struct(decl_struct.clone())),
            bi::Decl::Enum(decl_enum) => decls.push(uni::Decl::Enum(decl_enum.clone())),
            bi::Decl::Mapping(decl_mapping) => {
                let mapping_funcs = MappingFunctions::build(decl_mapping);
                decls.push(uni::Decl::Func(mapping_funcs.forward));
                decls.push(uni::Decl::Func(mapping_funcs.backward));
            }
        }
    }
    uni::Program { decls }
}

struct MappingFunctions {
    pub forward: uni::DeclFunc,
    pub backward: uni::DeclFunc,
}

impl MappingFunctions {
    fn build(mapping: &bi::DeclMapping) -> Self {
        let forward = Self::build_function(mapping, bi::Dir::Forward);
        let backward = Self::build_function(mapping, bi::Dir::Backward);
        Self { forward, backward }
    }

    fn build_function(mapping: &bi::DeclMapping, dir: bi::Dir) -> uni::DeclFunc {
        // Name
        let name = format!(
            "{}_{}",
            mapping.name,
            match dir {
                bi::Dir::Forward => "fwd",
                bi::Dir::Backward => "back",
            }
        );

        // Signature.
        let (input, output) = match dir {
            bi::Dir::Forward => (&mapping.left, &mapping.right),
            bi::Dir::Backward => (&mapping.right, &mapping.left),
        };
        let mut params = vec![uni::FuncParam {
            name: input.name.clone(),
            ty: input.ty.clone(),
        }];
        for ctx in &mapping.context {
            if ctx.dir == Some(dir) {
                params.push(uni::FuncParam {
                    name: ctx.name.clone(),
                    ty: ctx.ty.clone(),
                });
            }
        }

        // Body.
        let body = match dir {
            bi::Dir::Forward => mapping.body.iter().map(Self::build_stmt).collect(),
            bi::Dir::Backward => mapping.body.iter().rev().map(Self::build_stmt).collect(),
        };

        uni::DeclFunc {
            name,
            params,
            ret: output.ty.clone(),
            body,
        }
    }

    fn build_stmt(stmt: &bi::Stmt) -> uni::Stmt {
        todo!()
    }
}
