//! Synthesise a bidsl [`File`] of type declarations from an
//! [`isaspec::Module`].

use anyhow::{Context, Result, bail, ensure};
use bidsl::bi::{Decl, DeclKind, File, Ident};
use bidsl::types::{
    BackingType, Comparison, DeclEnum, DeclStruct, Field, Int, Predicate, Progression, Refined,
    Type,
};
use heck::ToSnakeCase;

/// Synthesise a bidsl declaration of each type the specification defines.
pub fn synthesize_types(module: &isaspec::Module) -> Result<File> {
    let mut decls = Vec::new();
    for ty in &module.types {
        decls.extend(decl_from_type(ty)?);
    }
    for entry in &module.entries {
        decls.push(decl_struct(struct_from_isaspec(&entry.ir)?));
        decls.push(decl_struct(encoding_struct(entry)?));
    }
    Ok(File { decls })
}

/// The declaration of a named type.
///
/// Custom types have no declarations here, since they are defined outside
/// the specification.
fn decl_from_type(ty: &isaspec::Type) -> Result<Option<Decl>> {
    Ok(match ty {
        isaspec::Type::Struct(s) => Some(decl_struct(struct_from_isaspec(s)?)),
        isaspec::Type::Enum(e) => Some(Decl::synthetic(DeclKind::Enum(DeclEnum {
            name: Ident::synthetic(&e.name),
            variants: e.variants.iter().map(Ident::synthetic).collect(),
        }))),
        isaspec::Type::Custom(_) => None,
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

fn type_from_primitive(primitive: &isaspec::Primitive) -> Result<Type> {
    Ok(match primitive {
        isaspec::Primitive::Bits(isaspec::Bits { width }) => Type::Int(Int::bits(*width)?),
        // A bounded field's backing holds its whole width, since decoding reads
        // every pattern of the field before checking the bound.
        isaspec::Primitive::Bounded(bounded) => Type::Int(Int::bounded(
            BackingType::for_bits(bounded.width())?,
            bounded.max(),
        )?),
        isaspec::Primitive::Progression(progression) => Type::Int(Int::new(
            BackingType::for_range(progression.min(), progression.max())?,
            Progression::from_range(progression.min(), progression.max(), progression.stride())?,
        )?),
    })
}

/// The type a field of the encoding struct takes.
pub(crate) fn field_type(field: &isaspec::EncodingField) -> Result<Type> {
    let width = field.value.width();
    Ok(match &field.declared_ty {
        None => Type::Int(Int::bits(width)?),
        Some(isaspec::SegmentType::Bounded(bounded)) => {
            type_from_primitive(&bounded.clone().into())?
        }
        Some(isaspec::SegmentType::Refined(refined)) => {
            let base = Int::bits(width)?;
            let predicate = predicate_from_isaspec(&refined.predicate, &base)?;
            Type::Refined(Refined { base, predicate })
        }
    })
}

/// bidsl's form of a predicate on a field of type `base`.
fn predicate_from_isaspec(predicate: &isaspec::Predicate, base: &Int) -> Result<Predicate> {
    let isaspec::Predicate::Excludes(isaspec::Excludes { pattern }) = predicate;
    let Some(range) = pattern.range() else {
        bail!("excluded pattern `{pattern}` is not a range");
    };
    let start = i64::try_from(*range.start())?;
    if range.start() == range.end() {
        return Ok(Predicate::Compare(Comparison::NotEqual, start));
    }
    ensure!(
        i128::from(*range.end()) == base.refinement().largest(),
        "excluded block `{pattern}` does not end at the field's largest value"
    );
    Ok(Predicate::Compare(Comparison::Less, start))
}

/// The snake-case name a field of the encoding struct takes.
pub(crate) fn field_name(field: &isaspec::EncodingField) -> String {
    field.name.to_snake_case()
}

fn encoding_struct(entry: &isaspec::Entry) -> Result<DeclStruct> {
    let fields = entry
        .encoding
        .fields()
        .iter()
        .map(|field| {
            Ok(Field {
                name: Ident::synthetic(field_name(field)),
                ty: field_type(field)
                    .with_context(|| format!("encoding {}: field {}", entry.name, field.name))?,
            })
        })
        .collect::<Result<_>>()?;
    Ok(DeclStruct {
        name: Ident::synthetic(format!("Enc{}", entry.ir.name)),
        fields,
    })
}
