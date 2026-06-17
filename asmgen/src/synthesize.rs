//! Synthesise a bidsl [`File`] of type declarations from an
//! [`isaspec::Module`].

use anyhow::{Result, bail};
use bidsl::bi::{Decl, DeclKind, File, Import, Origin, Pos};
use bidsl::types::{DeclEnum, DeclStruct, Field, Type};
use heck::ToSnakeCase;

/// Synthesise bidsl type declarations: named types, per-entry IR
/// structs, and per-entry encoding structs.
pub fn synthesize_types(module: &isaspec::Module) -> Result<File> {
    let mut decls = Vec::new();
    for ty in &module.types {
        decls.push(decl_from_type(ty)?);
    }
    for entry in &module.entries {
        decls.push(decl_struct(struct_from_isaspec(&entry.ir)?));
        decls.push(decl_struct(encoding_struct(entry)));
    }
    Ok(File {
        origin: Origin::Synthetic,
        imports: imports(module),
        decls,
    })
}

/// The imports the synthesised types need.
///
/// A `Bounded` field renders to the refined `U8Max` primitive, which lives
/// in the asm crate's `primitives` module, so that module must be imported.
fn imports(module: &isaspec::Module) -> Vec<Import> {
    let structs = module
        .types
        .iter()
        .filter_map(|ty| match ty {
            isaspec::Type::Struct(s) => Some(s),
            isaspec::Type::Enum(_) => None,
        })
        .chain(module.entries.iter().map(|entry| &entry.ir));
    let uses_primitives = structs
        .flat_map(|s| &s.fields)
        .any(|field| match &field.ty {
            isaspec::FieldType::Primitive(isaspec::Primitive::Bounded(_)) => true,
            isaspec::FieldType::Primitive(isaspec::Primitive::Bits(_))
            | isaspec::FieldType::Named(_) => false,
        });
    if uses_primitives {
        vec![Import {
            pos: Pos::default(),
            name: "primitives".to_string(),
        }]
    } else {
        Vec::new()
    }
}

fn decl_from_type(ty: &isaspec::Type) -> Result<Decl> {
    Ok(match ty {
        isaspec::Type::Struct(s) => DeclKind::Struct(struct_from_isaspec(s)?).into(),
        isaspec::Type::Enum(e) => DeclKind::Enum(DeclEnum {
            name: e.name.clone(),
            variants: e.variants.clone(),
        })
        .into(),
    })
}

fn decl_struct(s: DeclStruct) -> Decl {
    DeclKind::Struct(s).into()
}

fn struct_from_isaspec(s: &isaspec::StructType) -> Result<DeclStruct> {
    Ok(DeclStruct {
        name: s.name.clone(),
        fields: s
            .fields
            .iter()
            .map(field_from_isaspec)
            .collect::<Result<_>>()?,
    })
}

fn field_from_isaspec(f: &isaspec::Field) -> Result<Field> {
    Ok(Field {
        name: f.name.clone(),
        ty: type_from_isaspec(&f.ty)?,
    })
}

fn type_from_isaspec(ty: &isaspec::FieldType) -> Result<Type> {
    Ok(match ty {
        isaspec::FieldType::Named(name) => Type::Named(name.clone()),
        isaspec::FieldType::Primitive(isaspec::Primitive::Bits(isaspec::Bits { width })) => {
            Type::Bits(*width)
        }
        isaspec::FieldType::Primitive(isaspec::Primitive::Bounded(isaspec::Bounded {
            width,
            max,
        })) => {
            if *width > 8 {
                bail!(
                    "bounded field is {width} bits wide; only the u8-backed U8Max is \
                     available, so widths over 8 are unsupported"
                );
            }
            Type::Named(format!("U8Max<{max}>"))
        }
    })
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
