//! Synthesise a bidsl [`File`] of type declarations from an
//! [`isaspec::Module`].

use bidsl::bi::{Decl, DeclKind, File, Origin};
use bidsl::types::{DeclEnum, DeclStruct, Field, Type};
use heck::ToSnakeCase;

/// Synthesise bidsl type declarations: named types, per-entry IR
/// structs, and per-entry encoding structs.
pub fn synthesize_types(module: &isaspec::Module) -> File {
    let mut decls = Vec::new();
    for ty in &module.types {
        decls.push(decl_from_type(ty));
    }
    for entry in &module.entries {
        decls.push(decl_struct(struct_from_isaspec(&entry.ir)));
        decls.push(decl_struct(encoding_struct(entry)));
    }
    File {
        origin: Origin::Synthetic,
        imports: Vec::new(),
        decls,
    }
}

fn decl_from_type(ty: &isaspec::Type) -> Decl {
    match ty {
        isaspec::Type::Struct(s) => DeclKind::Struct(struct_from_isaspec(s)).into(),
        isaspec::Type::Enum(e) => DeclKind::Enum(DeclEnum {
            name: e.name.clone(),
            variants: e.variants.clone(),
        })
        .into(),
    }
}

fn decl_struct(s: DeclStruct) -> Decl {
    DeclKind::Struct(s).into()
}

fn struct_from_isaspec(s: &isaspec::StructType) -> DeclStruct {
    DeclStruct {
        name: s.name.clone(),
        fields: s.fields.iter().map(field_from_isaspec).collect(),
    }
}

fn field_from_isaspec(f: &isaspec::Field) -> Field {
    Field {
        name: f.name.clone(),
        ty: type_from_isaspec(&f.ty),
    }
}

fn type_from_isaspec(ty: &isaspec::FieldType) -> Type {
    match ty {
        isaspec::FieldType::Named(name) => Type::Named(name.clone()),
        isaspec::FieldType::Primitive(isaspec::Primitive::Bits { width }) => Type::Bits(*width),
    }
}

fn encoding_struct(entry: &isaspec::Entry) -> DeclStruct {
    let fields = entry
        .encoding
        .segments
        .iter()
        .filter(|segment| segment.is_variable())
        .filter_map(|segment| {
            let name = segment.name.as_ref()?;
            Some(Field {
                name: name.to_snake_case(),
                ty: Type::Bits(segment.value.width()),
            })
        })
        .collect();
    DeclStruct {
        name: format!("Enc{}", entry.ir.name),
        fields,
    }
}
