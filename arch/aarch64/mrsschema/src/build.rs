//! Translate loaded JSON Schema files into the [`crate::schema`] IR.

use std::{
    collections::{HashMap, HashSet, VecDeque},
    fmt,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result, bail, format_err};
use heck::{ToSnakeCase, ToUpperCamelCase};
use indexmap::{IndexMap, IndexSet};

use crate::{
    jsonschema::{File, ItemsSchema, PrimitiveType, Schema, SchemaOrBool, TypeTag},
    load::FileMap,
    resolve::{self, RefTarget},
    schema::{Field, Mapping, Module, Ty, TypeDef, TypeKind, UntaggedVariant, Variant},
};

/// Runtime-configurable options for [`build`].
#[derive(Debug, Default)]
pub struct BuildOptions {
    renames: HashMap<String, String>,
}

impl BuildOptions {
    pub fn new() -> Self {
        Self::default()
    }

    /// Map a JSON property key to a different Rust field name.
    pub fn rename(&mut self, from: &str, to: &str) {
        self.renames.insert(from.to_string(), to.to_string());
    }
}

/// Build a [`Module`] from the reachable subset of schemas starting at `entry`.
pub fn build(
    files: &FileMap,
    entry: &Path,
    schema_root: &Path,
    options: &BuildOptions,
) -> Result<Module> {
    let copyrights = copyrights(files);
    if copyrights.is_empty() {
        bail!(
            "no copyright line in the schema files under {}",
            schema_root.display()
        );
    }

    let entry_key = entry_file_key(entry, schema_root, files)?;
    let mut builder = Builder::new(files, options);
    builder.enqueue(SchemaRef::FileRoot(entry_key));
    while let Some(r) = builder.queue.pop_front() {
        builder.process(&r).with_context(|| format!("build {r}"))?;
    }
    builder.defs.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(Module {
        schemas: builder.schema_mappings(),
        types: builder.defs,
        copyrights,
    })
}

/// The copyright lines of `files`' license blocks, each once, in file order.
fn copyrights(files: &FileMap) -> Vec<String> {
    let mut lines = IndexSet::new();
    for file in files.values() {
        if let Some(line) = file.copyright() {
            lines.insert(line.to_string());
        }
    }
    lines.into_iter().collect()
}

fn entry_file_key(entry: &Path, schema_root: &Path, files: &FileMap) -> Result<String> {
    let canon_entry = entry.canonicalize().context("canonicalize entry")?;
    let canon_root = schema_root
        .canonicalize()
        .context("canonicalize schema root")?;
    let rel: PathBuf = canon_entry
        .strip_prefix(&canon_root)
        .with_context(|| format!("entry {} not under schema root", canon_entry.display()))?
        .with_extension("");
    let key = rel
        .to_str()
        .with_context(|| format!("non-UTF-8 entry path {}", rel.display()))?
        .replace('\\', "/");
    if !files.contains_key(&key) {
        bail!("entry key {key:?} not found in loaded file map");
    }
    Ok(key)
}

/// A reference into the [`FileMap`] that names a single schema.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
enum SchemaRef {
    FileRoot(String),
    Definition { file_key: String, name: String },
}

impl SchemaRef {
    /// Render as the dotted path form used by ARM's schema cross-references
    /// (e.g. `"Parameters.Boolean"`).
    fn dotted_path(&self) -> String {
        match self {
            Self::FileRoot(k) => k.replace('/', "."),
            Self::Definition { file_key, name } => {
                format!("{}.{name}", file_key.replace('/', "."))
            }
        }
    }
}

impl fmt::Display for SchemaRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileRoot(k) => write!(f, "file {k}"),
            Self::Definition { file_key, name } => {
                write!(f, "definition {name} in file {file_key}")
            }
        }
    }
}

struct Builder<'a> {
    files: &'a FileMap,
    options: &'a BuildOptions,
    /// Assigned Rust type name for each discovered named schema, in the order
    /// they were first seen.
    names: IndexMap<SchemaRef, String>,
    queue: VecDeque<SchemaRef>,
    /// Names of synthetic (inline-lifted) types we've already emitted, to
    /// guard against duplicate emission when the same schema is reached from
    /// multiple parents.
    synthetic: HashSet<String>,
    defs: Vec<TypeDef>,
}

/// Lexical context used to name types lifted from inline schemas.
#[derive(Debug, Default, Clone)]
struct PathCtx {
    segments: Vec<String>,
}

impl PathCtx {
    fn push(&self, segment: impl Into<String>) -> Self {
        let mut out = self.clone();
        out.segments.push(segment.into());
        out
    }

    fn joined(&self) -> String {
        self.segments
            .iter()
            .map(|s| s.to_upper_camel_case())
            .collect::<String>()
    }
}

impl<'a> Builder<'a> {
    fn new(files: &'a FileMap, options: &'a BuildOptions) -> Self {
        Self {
            files,
            options,
            names: IndexMap::new(),
            queue: VecDeque::new(),
            synthetic: HashSet::new(),
            defs: Vec::new(),
        }
    }

    /// Record `r` as a known named schema and queue it for processing if it
    /// hasn't been seen before. Returns the assigned Rust type name.
    fn enqueue(&mut self, r: SchemaRef) -> String {
        if let Some(name) = self.names.get(&r) {
            return name.clone();
        }
        let name = self.name_for(&r);
        self.names.insert(r.clone(), name.clone());
        self.queue.push_back(r);
        name
    }

    fn name_for(&self, r: &SchemaRef) -> String {
        let file = self.file_of(r);
        let prefix = file
            .title
            .as_deref()
            .unwrap_or_else(|| self.key_of(r))
            .to_upper_camel_case();
        match r {
            SchemaRef::FileRoot(_) => prefix,
            SchemaRef::Definition { name, .. } => {
                format!("{prefix}{}", name.to_upper_camel_case())
            }
        }
    }

    fn file_of(&self, r: &SchemaRef) -> &'a File {
        &self.files[self.key_of(r)]
    }

    fn key_of<'r>(&self, r: &'r SchemaRef) -> &'r str {
        match r {
            SchemaRef::FileRoot(k) => k,
            SchemaRef::Definition { file_key, .. } => file_key,
        }
    }

    fn schema_of(&self, r: &SchemaRef) -> &'a Schema {
        match r {
            SchemaRef::FileRoot(k) => &self.files[k].root,
            SchemaRef::Definition { file_key, name } => &self.files[file_key].definitions[name],
        }
    }

    /// Catalog every schema present in the source tree (file roots and
    /// definitions), recording for each whether the builder generated a
    /// corresponding type.
    fn schema_mappings(&self) -> HashMap<String, Mapping> {
        let mut out = HashMap::new();
        for (file_key, file) in self.files {
            let root = SchemaRef::FileRoot(file_key.clone());
            out.insert(root.dotted_path(), self.mapping_for(&root));
            for name in file.definitions.keys() {
                let def = SchemaRef::Definition {
                    file_key: file_key.clone(),
                    name: name.clone(),
                };
                out.insert(def.dotted_path(), self.mapping_for(&def));
            }
        }
        out
    }

    fn mapping_for(&self, r: &SchemaRef) -> Mapping {
        match self.names.get(r) {
            Some(name) => Mapping::TypeName(name.clone()),
            None => Mapping::NotGenerated,
        }
    }

    fn process(&mut self, r: &SchemaRef) -> Result<()> {
        let schema = self.schema_of(r);
        let file_key = self.key_of(r).to_string();
        let name = self.names[r].clone();
        let doc = schema_doc(schema);
        let path = PathCtx::default().push(name.clone());
        let kind = self.classify_top(schema, &file_key, &path)?;
        self.defs.push(TypeDef { name, kind, doc });
        Ok(())
    }

    /// Classify a top-level named schema as a [`TypeKind`].
    fn classify_top(
        &mut self,
        schema: &Schema,
        file_key: &str,
        path: &PathCtx,
    ) -> Result<TypeKind> {
        // `oneOf`/`anyOf` at the top level classifies directly, rather than
        // needing a wrapper newtype.
        if schema.ref_.is_none() {
            let variants = non_empty_union(schema);
            if let Some(variants) = variants {
                return self.classify_union(variants, file_key, path);
            }
        }

        // Object with declared properties is a struct. `_type` is kept as a
        // regular field; for tagged-enum variants, serde consumes the tag
        // before the struct sees it, so the field defaults to `None`.
        let is_struct = matches!(&schema.type_, Some(TypeTag::Single(PrimitiveType::Object)))
            && !schema.properties.is_empty();
        if is_struct {
            let fields = schema
                .properties
                .iter()
                .map(|(k, v)| self.build_field(k, v, &schema.required, file_key, path))
                .collect::<Result<Vec<_>>>()?;
            return Ok(TypeKind::Struct { fields });
        }

        // Anything else (pure $ref, primitive, map, array) is a newtype.
        let inner = self.ty_for(schema, file_key, path)?;
        Ok(TypeKind::Newtype { inner })
    }

    /// Classify a union (`oneOf`/`anyOf`) as a [`TypeKind`] for emission
    /// at a top-level named position.
    fn classify_union(
        &mut self,
        variants: &[Schema],
        file_key: &str,
        path: &PathCtx,
    ) -> Result<TypeKind> {
        let (non_null, has_null) = split_nullable(variants);
        if has_null {
            // Push an extra segment so any synthetic inner type doesn't
            // collide with the outer named type wrapping it.
            let inner_path = path.push("Inner");
            let inner = self.union_to_ty(&non_null, file_key, &inner_path)?;
            return Ok(TypeKind::Newtype {
                inner: Ty::Option(Box::new(inner)),
            });
        }
        self.classify_union_body(&non_null, file_key, path)
    }

    /// Resolve a union (`oneOf`/`anyOf`) to a [`Ty`], synthesizing a named
    /// type when the union has multiple non-null variants.
    fn union_to_ty(&mut self, variants: &[&Schema], file_key: &str, path: &PathCtx) -> Result<Ty> {
        match variants {
            [] => bail!("nullable union with no non-null variants"),
            [only] => self.ty_for(only, file_key, path),
            _ => {
                let kind = self.classify_union_body(variants, file_key, path)?;
                Ok(Ty::Named(self.synthesize_type_def(path, kind)))
            }
        }
    }

    /// Classify a non-null variant list as either a tagged or untagged enum,
    /// or fail with a descriptive error if neither scheme applies.
    fn classify_union_body(
        &mut self,
        variants: &[&Schema],
        file_key: &str,
        path: &PathCtx,
    ) -> Result<TypeKind> {
        // Tagged: every variant is a ref to a struct with a `_type`
        // discriminator we can statically extract.
        if variants.iter().all(|s| s.ref_.is_some())
            && self.all_variants_have_tag(variants, file_key)?
        {
            let vs = variants
                .iter()
                .map(|s| self.build_variant(s, file_key))
                .collect::<Result<Vec<_>>>()?;
            return Ok(TypeKind::TaggedEnum {
                tag: "_type".to_string(),
                variants: vs,
            });
        }
        if let Some(vs) = self.try_untagged_variants(variants, file_key, path)? {
            return Ok(TypeKind::UntaggedEnum { variants: vs });
        }
        bail!(
            "{}: unclassifiable union (not all refs with tags, not all nameable primitives)",
            path.joined()
        )
    }

    /// Check whether every ref-bodied variant resolves to a schema with a
    /// single-value `_type` enum property.
    fn all_variants_have_tag(&self, variants: &[&Schema], file_key: &str) -> Result<bool> {
        for v in variants {
            let Some(ref_) = &v.ref_ else {
                return Ok(false);
            };
            let target = resolve::resolve(self.files, file_key, ref_)?;
            let target_ref = named_ref(&target)?;
            if variant_tag(self.schema_of(&target_ref))?.is_none() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Attempt to classify each variant as an [`UntaggedVariant`]. Returns
    /// `None` if any variant cannot be assigned a clean Rust name.
    fn try_untagged_variants(
        &mut self,
        variants: &[&Schema],
        file_key: &str,
        path: &PathCtx,
    ) -> Result<Option<Vec<UntaggedVariant>>> {
        let mut out = Vec::with_capacity(variants.len());
        for (i, v) in variants.iter().enumerate() {
            let variant_path = path.push(format!("variant{i}"));
            let inner = self.ty_for(v, file_key, &variant_path)?;
            let Some(name) = variant_name_for_ty(&inner) else {
                return Ok(None);
            };
            out.push(UntaggedVariant {
                name,
                inner: box_if_named(inner),
                doc: schema_doc(v),
            });
        }
        Ok(Some(out))
    }

    /// Emit a synthetic [`TypeDef`] if the path's name hasn't been seen and
    /// return its Rust name.
    fn synthesize_type_def(&mut self, path: &PathCtx, kind: TypeKind) -> String {
        let name = path.joined();
        if self.synthetic.insert(name.clone()) {
            self.defs.push(TypeDef {
                name: name.clone(),
                kind,
                doc: Vec::new(),
            });
        }
        name
    }

    /// If `schema` describes a map (patternProperties or schema-form
    /// additionalProperties), return the value type.
    fn map_value_ty(
        &mut self,
        schema: &Schema,
        file_key: &str,
        path: &PathCtx,
    ) -> Result<Option<Ty>> {
        let value_path = path.push("value");
        if let Some(SchemaOrBool::Schema(value_schema)) = &schema.additional_properties {
            return Ok(Some(self.ty_for(value_schema, file_key, &value_path)?));
        }
        if let Some((_, value_schema)) = schema.pattern_properties.iter().next() {
            if schema.pattern_properties.len() > 1 {
                bail!("multiple patternProperties entries not supported");
            }
            return Ok(Some(self.ty_for(value_schema, file_key, &value_path)?));
        }
        Ok(None)
    }

    fn build_variant(&mut self, schema: &Schema, file_key: &str) -> Result<Variant> {
        let ref_ = schema
            .ref_
            .as_deref()
            .context("tagged-enum variant must be a $ref")?;
        let target = resolve::resolve(self.files, file_key, ref_)?;
        let target_ref = named_ref(&target)?;
        let type_name = self.enqueue(target_ref.clone());
        let tag = variant_tag(self.schema_of(&target_ref))
            .with_context(|| format!("malformed `_type` in {type_name}"))?
            .ok_or_else(|| format_err!("{type_name} has no `_type` discriminator"))?;
        Ok(Variant {
            // Target Rust type name as the variant name; the wire tag is
            // preserved via `#[serde(rename = ...)]`. Shares the convention
            // with untagged variants and relies on the file-title uniqueness
            // invariant that struct emission already depends on.
            name: type_name.clone(),
            tag,
            inner: Ty::Boxed(Box::new(Ty::Named(type_name))),
            doc: schema_doc(schema),
        })
    }

    fn build_field(
        &mut self,
        key: &str,
        schema: &Schema,
        required: &[String],
        file_key: &str,
        path: &PathCtx,
    ) -> Result<Field> {
        let (name, rename) = match self.options.renames.get(key) {
            Some(to) => (to.clone(), Some(key.to_string())),
            None => rust_field_name(key),
        };
        let field_path = path.push(key);
        let doc = schema_doc(schema);
        let ty = self
            .ty_for(schema, file_key, &field_path)
            .with_context(|| format!("field {key:?}"))?;
        let required = required.iter().any(|r| r == key);
        Ok(Field {
            name,
            rename,
            ty,
            required,
            doc,
        })
    }

    /// Resolve a schema to a [`Ty`] (the field's Rust type expression).
    fn ty_for(&mut self, schema: &Schema, file_key: &str, path: &PathCtx) -> Result<Ty> {
        if let Some(ref_) = &schema.ref_ {
            let target = resolve::resolve(self.files, file_key, ref_)?;
            if let RefTarget::Property { file_key, name } = &target {
                // Inline the referenced property's schema.
                let prop = self.files[file_key]
                    .root
                    .properties
                    .get(name)
                    .with_context(|| format!("property {name:?} not found in {file_key}"))?;
                return self.ty_for(prop, file_key, path);
            }
            let target_ref = named_ref(&target)?;
            let name = self.enqueue(target_ref);
            return Ok(Ty::Named(name));
        }

        if let Some(variants) = non_empty_union(schema) {
            let (non_null, has_null) = split_nullable(variants);
            let inner = self.union_to_ty(&non_null, file_key, path)?;
            return Ok(if has_null {
                Ty::Option(Box::new(inner))
            } else {
                inner
            });
        }

        // An empty schema (no ref, no oneOf, no type, no structural keywords)
        // accepts any JSON value.
        if schema.is_empty() {
            return Ok(Ty::Json);
        }

        match schema_type(schema)? {
            SchemaType::Primitive(prim) => self.primitive_ty(prim, schema, file_key, path),
            SchemaType::Nullable(prim) => {
                let inner = self.primitive_ty(prim, schema, file_key, path)?;
                Ok(Ty::Option(Box::new(inner)))
            }
        }
    }

    fn primitive_ty(
        &mut self,
        prim: PrimitiveType,
        schema: &Schema,
        file_key: &str,
        path: &PathCtx,
    ) -> Result<Ty> {
        match prim {
            PrimitiveType::Boolean => Ok(Ty::Bool),
            PrimitiveType::Integer | PrimitiveType::Number => Ok(Ty::I64),
            PrimitiveType::String => Ok(Ty::String),
            PrimitiveType::Null => bail!("bare `type: null` is not a usable field type"),
            PrimitiveType::Array => {
                let items = schema.items.as_ref().context("array type without items")?;
                let item_path = path.push("item");
                let inner = match items {
                    ItemsSchema::Single(s) => self.ty_for(s, file_key, &item_path)?,
                    ItemsSchema::Tuple(xs) if xs.len() == 1 => {
                        self.ty_for(&xs[0], file_key, &item_path)?
                    }
                    ItemsSchema::Tuple(_) => bail!("tuple-form items with != 1 entry"),
                };
                Ok(Ty::Vec(Box::new(inner)))
            }
            PrimitiveType::Object => {
                if let Some(inner) = self.map_value_ty(schema, file_key, path)? {
                    return Ok(Ty::Map(Box::new(inner)));
                }
                // Inline struct: lift to a synthetic named type. These are
                // untagged-enum variants; serde doesn't consume `_type`, so
                // we keep it as a struct field.
                if !schema.properties.is_empty() {
                    let fields = schema
                        .properties
                        .iter()
                        .map(|(k, v)| self.build_field(k, v, &schema.required, file_key, path))
                        .collect::<Result<Vec<_>>>()?;
                    let name = self.synthesize_type_def(path, TypeKind::Struct { fields });
                    return Ok(Ty::Named(name));
                }
                // No properties, no map: interpret the bool form explicitly
                // so "strict empty" doesn't silently become "accept anything".
                if matches!(
                    schema.additional_properties,
                    Some(SchemaOrBool::Bool(false))
                ) {
                    bail!(
                        "{}: strict-empty object (`additionalProperties: false` with no `properties`) has no Rust representation",
                        path.joined()
                    );
                }
                Ok(Ty::Json)
            }
        }
    }
}

/// The effective primitive type of a schema node, whether declared or
/// inferred from keywords.
enum SchemaType {
    Primitive(PrimitiveType),
    /// A `type: ["T", "null"]` nullable declaration.
    Nullable(PrimitiveType),
}

/// Determine the primitive type of a schema, from its `type` keyword if
/// declared or otherwise inferred from structural keywords (`items` implies
/// array; `properties` etc. imply object).
fn schema_type(schema: &Schema) -> Result<SchemaType> {
    match &schema.type_ {
        Some(TypeTag::Single(prim)) => Ok(SchemaType::Primitive(*prim)),
        Some(TypeTag::Multi(types)) => nullable_multi(types),
        None => infer_primitive(schema)
            .map(SchemaType::Primitive)
            .context("schema has no `type` and no inferable structural keywords"),
    }
}

/// Parse a `type: [...]` list as a nullable primitive.
fn nullable_multi(types: &[PrimitiveType]) -> Result<SchemaType> {
    let mut non_null = types.iter().filter(|t| **t != PrimitiveType::Null);
    let first = non_null
        .next()
        .copied()
        .with_context(|| format!("type list {types:?} contains only null"))?;
    if non_null.next().is_some() || types.len() != 2 {
        bail!("unsupported type list {types:?} (expected `[T, \"null\"]`)");
    }
    Ok(SchemaType::Nullable(first))
}

/// Infer a primitive type from structural keywords on a schema with no
/// declared `type`. Returns `None` if no keyword uniquely identifies a type.
fn infer_primitive(schema: &Schema) -> Option<PrimitiveType> {
    if schema.items.is_some() {
        Some(PrimitiveType::Array)
    } else if !schema.properties.is_empty()
        || !schema.pattern_properties.is_empty()
        || schema.additional_properties.is_some()
    {
        Some(PrimitiveType::Object)
    } else if !schema.enum_.is_empty() {
        // An `enum` list (AARCHMRS always uses nullable strings) implies a
        // string type.
        Some(PrimitiveType::String)
    } else {
        None
    }
}

/// Destructure a `RefTarget` into a named-schema reference. Property refs
/// are handled separately by `ty_for` (inlined at the use site) and are not
/// valid here, where a name in the IR is required.
fn named_ref(t: &RefTarget) -> Result<SchemaRef> {
    match t {
        RefTarget::FileRoot { file_key } => Ok(SchemaRef::FileRoot(file_key.clone())),
        RefTarget::Definition { file_key, name } => Ok(SchemaRef::Definition {
            file_key: file_key.clone(),
            name: name.clone(),
        }),
        RefTarget::Property { file_key, name } => {
            bail!(
                "property ref `{file_key}#/properties/{name}` cannot be named; \
                 inline it at the use site via `ty_for`"
            )
        }
    }
}

/// Return the first non-empty `oneOf`/`anyOf` list on a schema, if any.
fn non_empty_union(schema: &Schema) -> Option<&[Schema]> {
    if !schema.one_of.is_empty() {
        Some(&schema.one_of)
    } else if !schema.any_of.is_empty() {
        Some(&schema.any_of)
    } else {
        None
    }
}

/// Partition union variants into the non-null ones and a flag for whether
/// a `{type: null}` variant was present.
fn split_nullable(variants: &[Schema]) -> (Vec<&Schema>, bool) {
    let mut non_null = Vec::new();
    let mut has_null = false;
    for v in variants {
        if is_null_variant(v) {
            has_null = true;
        } else {
            non_null.push(v);
        }
    }
    (non_null, has_null)
}

fn is_null_variant(schema: &Schema) -> bool {
    matches!(&schema.type_, Some(TypeTag::Single(PrimitiveType::Null)))
        && schema.ref_.is_none()
        && schema.one_of.is_empty()
        && schema.any_of.is_empty()
}

/// Wrap a direct [`Ty::Named`] in [`Ty::Boxed`] to break recursive cycles
/// when it appears as an enum variant's inner type. Other shapes pass
/// through unchanged: `Vec`/`Map` already break cycles via heap storage.
fn box_if_named(ty: Ty) -> Ty {
    match ty {
        Ty::Named(_) => Ty::Boxed(Box::new(ty)),
        other => other,
    }
}

/// Derive a Rust variant name for an untagged-enum member from its resolved
/// [`Ty`]. Returns `None` for unnameable shapes (e.g. maps, `Ty::Json`).
fn variant_name_for_ty(ty: &Ty) -> Option<String> {
    match ty {
        Ty::Named(n) => Some(n.clone()),
        Ty::String => Some("String".to_string()),
        Ty::Bool => Some("Bool".to_string()),
        Ty::I64 => Some("Integer".to_string()),
        Ty::Vec(inner) => Some(format!("{}Array", variant_name_for_ty(inner)?)),
        Ty::Boxed(inner) => variant_name_for_ty(inner),
        Ty::Option(_) | Ty::Map(_) | Ty::Json => None,
    }
}

/// Extract the single-value `_type` enum tag from a schema's `properties`.
/// `Ok(None)` means the property is absent; `Err` means it exists but is
/// malformed.
fn variant_tag(schema: &Schema) -> Result<Option<String>> {
    let Some(type_prop) = schema.properties.get("_type") else {
        return Ok(None);
    };
    match type_prop.enum_.as_slice() {
        [Some(tag)] => Ok(Some(tag.clone())),
        _ => bail!("`_type` property does not have a single-string enum"),
    }
}

fn schema_doc(schema: &Schema) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(info) = &schema.info {
        out.extend(info.lines());
    }
    if let Some(desc) = &schema.description {
        if !out.is_empty() {
            out.push(String::new());
        }
        out.push(desc.clone());
    }
    out
}

/// Translate a JSON property key to a valid Rust identifier, returning a
/// `#[serde(rename)]` if the translated name differs.
fn rust_field_name(key: &str) -> (String, Option<String>) {
    // Preserve a leading underscore so schema-internal keys like `_type` and
    // `_meta` don't collide with their un-prefixed counterparts after
    // snake_casing.
    let snake = match key.strip_prefix('_') {
        Some(body) => format!("_{}", body.to_snake_case()),
        None => key.to_snake_case(),
    };
    let name = match syn::parse_str::<syn::Ident>(&snake) {
        Ok(_) => snake,
        // Leading digit or empty: prepend underscore to produce a valid ident.
        Err(_) if snake.is_empty() || snake.starts_with(|c: char| c.is_ascii_digit()) => {
            format!("_{snake}")
        }
        // Keyword or other invalid ident: append underscore.
        Err(_) => format!("{snake}_"),
    };
    let rename = if name == key {
        None
    } else {
        Some(key.to_string())
    };
    (name, rename)
}
