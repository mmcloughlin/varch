//! Synthesise a bidsl [`File`] of type declarations from an
//! [`isaspec::Module`].

use anyhow::{Result, bail};
use bidsl::bi::{Decl, DeclKind, File, Ident};
use bidsl::types::{Bound, Bounded, DeclEnum, DeclStruct, Field, Type, Uint};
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
        decls.push(decl_struct(encoding_struct(entry)?));
    }
    Ok(File { decls })
}

fn decl_from_type(ty: &isaspec::Type) -> Result<Decl> {
    Ok(match ty {
        isaspec::Type::Struct(s) => Decl::synthetic(DeclKind::Struct(struct_from_isaspec(s)?)),
        isaspec::Type::Enum(e) => Decl::synthetic(DeclKind::Enum(DeclEnum {
            name: Ident::synthetic(&e.name),
            variants: e.variants.iter().map(Ident::synthetic).collect(),
        })),
    })
}

fn decl_struct(s: DeclStruct) -> Decl {
    Decl::synthetic(DeclKind::Struct(s))
}

fn struct_from_isaspec(s: &isaspec::StructType) -> Result<DeclStruct> {
    Ok(DeclStruct {
        name: Ident::synthetic(&s.name),
        fields: s
            .fields
            .iter()
            .map(field_from_isaspec)
            .collect::<Result<_>>()?,
    })
}

fn field_from_isaspec(f: &isaspec::Field) -> Result<Field> {
    Ok(Field {
        name: Ident::synthetic(&f.name),
        ty: type_from_isaspec(&f.ty)?,
    })
}

fn type_from_isaspec(ty: &isaspec::FieldType) -> Result<Type> {
    Ok(match ty {
        isaspec::FieldType::Named(name) => Type::Named(Ident::synthetic(name)),
        isaspec::FieldType::Primitive(primitive) => type_from_primitive(primitive)?,
    })
}

pub(crate) fn type_from_primitive(primitive: &isaspec::Primitive) -> Result<Type> {
    Ok(match primitive {
        isaspec::Primitive::Bits(isaspec::Bits { width }) => Type::Bits(*width),
        isaspec::Primitive::Bounded(isaspec::Bounded { width, max }) => {
            let Ok(max) = u16::try_from(*max) else {
                bail!("field bound {max} exceeds the supported 16 bits");
            };
            Type::Bounded(Bounded {
                backing: backing_uint(*width)?,
                max: Bound::Lit(max),
            })
        }
    })
}

/// The snake-case name a named variable segment takes as a struct field.
pub(crate) fn field_name(seg: &isaspec::Segment) -> String {
    seg.name
        .as_deref()
        .expect("variable_named_segments yields named segments")
        .to_snake_case()
}

/// The raw unsigned integer that backs a field of the given bit width.
pub(crate) fn backing_uint(width: u8) -> Result<Uint> {
    match width {
        1..=8 => Ok(Uint::U8),
        9..=16 => Ok(Uint::U16),
        _ => bail!("field width {width} exceeds the supported 16 bits"),
    }
}

fn encoding_struct(entry: &isaspec::Entry) -> Result<DeclStruct> {
    let fields = entry
        .encoding
        .variable_named_segments()
        .map(|segment| {
            Ok(Field {
                name: Ident::synthetic(field_name(segment)),
                ty: type_from_primitive(&segment.ty())?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(DeclStruct {
        name: Ident::synthetic(format!("Enc{}", entry.ir.name)),
        fields,
    })
}
