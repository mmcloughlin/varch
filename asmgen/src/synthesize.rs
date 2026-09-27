//! Synthesise a bidsl [`File`] of type declarations from an
//! [`isaspec::Module`].

use anyhow::{Context, Result};
use bidsl::bi::{Decl, DeclKind, File, Ident};
use bidsl::types::{BackingType, DeclEnum, DeclStruct, Field, Int, Progression, Type};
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
        isaspec::Primitive::Bits(isaspec::Bits { width }) => Type::Int(Int::bits(*width)?),
        // A bounded field's backing holds its whole width, since decoding reads
        // every pattern of the field before checking the bound.
        isaspec::Primitive::Bounded(bounded) => Type::Int(Int::bounded(
            BackingType::for_bits(bounded.width())?,
            bounded.max(),
        )?),
        // A progression is never a field's type, so decoding never reads a
        // whole field into it, and its backing need hold only its own values.
        isaspec::Primitive::Progression(progression) => Type::Int(Int::new(
            BackingType::for_range(progression.min(), progression.max())?,
            Progression::from_range(progression.min(), progression.max(), progression.stride())?,
        )?),
    })
}

/// The snake-case name a named variable segment takes as a struct field.
pub(crate) fn field_name(seg: &isaspec::Segment) -> String {
    seg.name
        .as_deref()
        .expect("variable_named_segments yields named segments")
        .to_snake_case()
}

fn encoding_struct(entry: &isaspec::Entry) -> Result<DeclStruct> {
    let fields = entry
        .encoding
        .variable_named_segments()
        .map(|segment| {
            Ok(Field {
                name: Ident::synthetic(field_name(segment)),
                ty: type_from_primitive(&segment.ty()).with_context(|| {
                    format!("encoding {}: field {:?}", entry.name, segment.name)
                })?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(DeclStruct {
        name: Ident::synthetic(format!("Enc{}", entry.ir.name)),
        fields,
    })
}
