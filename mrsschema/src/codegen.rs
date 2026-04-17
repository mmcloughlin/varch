//! Emit Rust code from the [`crate::schema`] IR.

use std::io::{self, Write};

use crate::schema::{Field, Module, Ty, TypeDef, TypeKind, UntaggedVariant, Variant};

/// Write the generated Rust source for `module` to `out`.
pub fn emit(out: &mut dyn Write, module: &Module) -> io::Result<()> {
    emit_header(out)?;
    for def in &module.types {
        writeln!(out)?;
        emit_type_def(out, def)?;
    }
    Ok(())
}

fn emit_header(out: &mut dyn Write) -> io::Result<()> {
    writeln!(
        out,
        "//! Generated types for the AARCHMRS machine-readable data schema."
    )?;
    writeln!(out, "//!")?;
    writeln!(
        out,
        "//! Do not edit by hand; regenerate via `cargo run -p mrsschema`."
    )?;
    writeln!(out)?;
    writeln!(out, "use indexmap::IndexMap;")?;
    writeln!(out, "use serde::{{Deserialize, Serialize}};")
}

fn emit_type_def(out: &mut dyn Write, def: &TypeDef) -> io::Result<()> {
    match &def.kind {
        TypeKind::Struct { fields } => emit_struct(out, &def.name, fields),
        TypeKind::TaggedEnum { tag, variants } => emit_tagged_enum(out, &def.name, tag, variants),
        TypeKind::UntaggedEnum { variants } => emit_untagged_enum(out, &def.name, variants),
        TypeKind::Newtype { inner } => emit_newtype(out, &def.name, inner),
    }
}

fn emit_struct(out: &mut dyn Write, name: &str, fields: &[Field]) -> io::Result<()> {
    writeln!(
        out,
        "#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]"
    )?;
    writeln!(out, "#[serde(deny_unknown_fields)]")?;
    writeln!(out, "pub struct {name} {{")?;
    for field in fields {
        emit_field(out, field)?;
    }
    writeln!(out, "}}")
}

fn emit_field(out: &mut dyn Write, field: &Field) -> io::Result<()> {
    // A field is "wrap-optional" when the schema says it's optional (absent
    // allowed) but the value type isn't already nullable. We emit `Option<T>`
    // and skip serialization when `None` so absent fields remain absent on
    // round-trip.
    let wrap_option = !field.required && !matches!(field.ty, Ty::Option(_));
    let attrs = field_serde_attrs(field, wrap_option);
    if !attrs.is_empty() {
        writeln!(out, "    #[serde({})]", attrs.join(", "))?;
    }
    let ty = render_ty(&field.ty);
    let ty = if wrap_option {
        format!("Option<{ty}>")
    } else {
        ty
    };
    writeln!(out, "    pub {}: {ty},", field.name)
}

fn field_serde_attrs(field: &Field, wrap_option: bool) -> Vec<String> {
    let mut parts = Vec::new();
    if let Some(rename) = &field.rename {
        parts.push(format!("rename = {rename:?}"));
    }
    if wrap_option {
        // Field is optional (absent allowed), not nullable: absent ⇄ None,
        // present ⇄ Some. `skip_serializing_if` preserves absence on output.
        parts.push("default".to_string());
        parts.push(r#"skip_serializing_if = "Option::is_none""#.to_string());
    } else if !field.required {
        // Field is optional and nullable: absence and explicit null both
        // collapse to `None` at the typed level. Keep `default` so absent
        // input deserializes; emit `null` on output.
        parts.push("default".to_string());
    }
    parts
}

fn emit_tagged_enum(
    out: &mut dyn Write,
    name: &str,
    tag: &str,
    variants: &[Variant],
) -> io::Result<()> {
    writeln!(
        out,
        "#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]"
    )?;
    writeln!(out, "#[serde(tag = {tag:?})]")?;
    writeln!(out, "pub enum {name} {{")?;
    for v in variants {
        writeln!(out, "    #[serde(rename = {:?})]", v.tag)?;
        writeln!(out, "    {}({}),", v.name, render_ty(&v.inner))?;
    }
    writeln!(out, "}}")
}

fn emit_untagged_enum(
    out: &mut dyn Write,
    name: &str,
    variants: &[UntaggedVariant],
) -> io::Result<()> {
    writeln!(
        out,
        "#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]"
    )?;
    writeln!(out, "#[serde(untagged)]")?;
    writeln!(out, "pub enum {name} {{")?;
    for v in variants {
        writeln!(out, "    {}({}),", v.name, render_ty(&v.inner))?;
    }
    writeln!(out, "}}")
}

fn emit_newtype(out: &mut dyn Write, name: &str, inner: &Ty) -> io::Result<()> {
    writeln!(
        out,
        "#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]"
    )?;
    writeln!(out, "#[serde(transparent)]")?;
    writeln!(out, "pub struct {name}(pub {});", render_ty(inner))
}

fn render_ty(ty: &Ty) -> String {
    match ty {
        Ty::Bool => "bool".to_string(),
        Ty::I64 => "i64".to_string(),
        Ty::String => "String".to_string(),
        Ty::Json => "serde_json::Value".to_string(),
        Ty::Vec(inner) => format!("Vec<{}>", render_ty(inner)),
        Ty::Option(inner) => format!("Option<{}>", render_ty(inner)),
        Ty::Map(inner) => format!("IndexMap<String, {}>", render_ty(inner)),
        Ty::Named(name) => name.clone(),
        Ty::Boxed(inner) => format!("Box<{}>", render_ty(inner)),
    }
}
