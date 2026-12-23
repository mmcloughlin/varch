//! Typed representation of the JSON Schema subset this generator consumes.

use indexmap::IndexMap;
use serde::Deserialize;

/// A loaded schema file.
#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct File {
    #[serde(rename = "$schema")]
    pub schema_url: Option<String>,
    pub license: Option<License>,
    pub title: Option<String>,
    pub definitions: IndexMap<String, Schema>,
    #[serde(flatten)]
    pub root: Schema,
}

impl File {
    /// The copyright line of the file's license block, if it has one.
    pub fn copyright(&self) -> Option<&str> {
        let license = self.license.as_ref()?;
        license.copyright.as_deref()
    }
}

/// A per-file license block.
#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct License {
    pub copyright: Option<String>,
    pub info: Option<String>,
}

/// A JSON Schema node.
#[derive(Debug, Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Schema {
    #[serde(rename = "$ref")]
    pub ref_: Option<String>,
    pub one_of: Vec<Schema>,
    pub any_of: Vec<Schema>,
    #[serde(rename = "type")]
    pub type_: Option<TypeTag>,
    pub properties: IndexMap<String, Schema>,
    pub required: Vec<String>,
    pub additional_properties: Option<SchemaOrBool>,
    pub pattern_properties: IndexMap<String, Schema>,
    pub property_names: Option<Box<Schema>>,
    pub min_properties: Option<i64>,
    pub items: Option<ItemsSchema>,
    pub additional_items: Option<bool>,
    pub min_items: Option<i64>,
    pub unique_items: Option<bool>,
    #[serde(rename = "enum")]
    pub enum_: Vec<Option<String>>,
    pub title: Option<String>,
    pub minimum: Option<i64>,
    pub pattern: Option<String>,
    pub max_length: Option<i64>,
    pub info: Option<InfoDoc>,
    pub description: Option<String>,
    pub default: Option<serde_json::Value>,
    pub examples: Vec<serde_json::Value>,
    pub see: Option<String>,
    pub deprecated: Option<Deprecated>,
}

impl Schema {
    /// True if the schema contains no structural or type keywords, meaning
    /// it accepts any JSON value.
    pub fn is_empty(&self) -> bool {
        self.ref_.is_none()
            && self.one_of.is_empty()
            && self.any_of.is_empty()
            && self.type_.is_none()
            && self.properties.is_empty()
            && self.pattern_properties.is_empty()
            && self.additional_properties.is_none()
            && self.items.is_none()
            && self.enum_.is_empty()
    }
}

/// The `items` keyword: either a single schema (applies to all elements) or
/// an array of schemas (tuple validation).
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum ItemsSchema {
    Single(Box<Schema>),
    Tuple(Vec<Schema>),
}

/// A schema expressed as either a boolean or a nested schema object. Used by
/// keywords like `additionalProperties` where `true`/`false` are shorthand
/// for "match anything" / "match nothing".
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum SchemaOrBool {
    Bool(bool),
    Schema(Box<Schema>),
}

/// The `deprecated` annotation: either a boolean flag or a prose reason.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum Deprecated {
    Flag(bool),
    Reason(String),
}

/// Documentation annotation: either a line or a nested list of lines.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum InfoDoc {
    Line(String),
    Lines(Vec<InfoDoc>),
}

impl InfoDoc {
    /// Flatten into a list of lines. Top-level array elements become
    /// separate paragraphs (separated by a blank line); nested arrays
    /// flatten into lines of the enclosing paragraph. This mirrors
    /// ARM's `Text` format documented in `schema/Text.json`.
    pub fn lines(&self) -> Vec<String> {
        match self {
            Self::Line(s) => vec![s.clone()],
            Self::Lines(xs) => {
                let mut out = Vec::new();
                for (i, x) in xs.iter().enumerate() {
                    if i > 0 {
                        out.push(String::new());
                    }
                    x.flatten(&mut out);
                }
                out
            }
        }
    }

    fn flatten(&self, out: &mut Vec<String>) {
        match self {
            Self::Line(s) => out.push(s.clone()),
            Self::Lines(xs) => {
                for x in xs {
                    x.flatten(out);
                }
            }
        }
    }
}

/// The `type` keyword: a single primitive or a list of primitives.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum TypeTag {
    Single(PrimitiveType),
    Multi(Vec<PrimitiveType>),
}

/// JSON Schema primitive type names.
#[derive(Debug, Deserialize, Clone, Copy, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum PrimitiveType {
    Object,
    Array,
    String,
    Integer,
    Number,
    Boolean,
    Null,
}
