//! `$ref` resolution over a [`FileMap`].

use anyhow::{Context, Result, bail, format_err};
use jsonptr::{Pointer, Token};

use crate::load::FileMap;

/// A resolved reference target.
#[derive(Debug, Clone)]
pub enum RefTarget {
    /// The root `Schema` of the file with this key.
    FileRoot { file_key: String },
    /// An entry in the file's `definitions` map.
    Definition { file_key: String, name: String },
    /// A property of the file's root schema.
    Property { file_key: String, name: String },
}

/// Resolve a `$ref` string against the file it appears in.
pub fn resolve(files: &FileMap, from_key: &str, raw: &str) -> Result<RefTarget> {
    if raw == "#" {
        return Ok(RefTarget::FileRoot {
            file_key: from_key.to_string(),
        });
    }

    if let Some(fragment) = raw.strip_prefix('#') {
        return resolve_fragment(from_key, fragment);
    }

    let (path_part, fragment) = match raw.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (raw, None),
    };

    let target_key = resolve_file_key(files, from_key, path_part)
        .with_context(|| format!("resolving `$ref` {raw:?} from {from_key}"))?;

    match fragment {
        None => Ok(RefTarget::FileRoot {
            file_key: target_key,
        }),
        Some(frag) => resolve_fragment(&target_key, frag),
    }
}

/// Parse a JSON Pointer fragment per RFC 6901 and classify it as a
/// supported [`RefTarget`].
fn resolve_fragment(file_key: &str, fragment: &str) -> Result<RefTarget> {
    // Tolerate the ARM schema's one malformed fragment (missing leading `/`)
    // by ensuring the pointer starts with `/` before delegating to `jsonptr`.
    let normalized: String;
    let pointer_str = if fragment.is_empty() || fragment.starts_with('/') {
        fragment
    } else {
        normalized = format!("/{fragment}");
        &normalized
    };

    let pointer = Pointer::parse(pointer_str)
        .with_context(|| format!("parse JSON Pointer {pointer_str:?} in {file_key}"))?;

    let mut tokens = pointer.tokens();
    let first = tokens.next();
    let second = tokens.next();
    let rest = tokens.next();

    match (
        first.as_ref().map(Token::decoded),
        second.as_ref().map(Token::decoded),
        rest,
    ) {
        (Some(section), Some(name), None) if section == "definitions" => {
            Ok(RefTarget::Definition {
                file_key: file_key.to_string(),
                name: name.into_owned(),
            })
        }
        (Some(section), Some(name), None) if section == "properties" => Ok(RefTarget::Property {
            file_key: file_key.to_string(),
            name: name.into_owned(),
        }),
        _ => bail!("unsupported `$ref` fragment {pointer_str:?} in {file_key}"),
    }
}

/// Resolve a relative schema-file path from one file to another and return
/// the target file's stem key in the [`FileMap`].
fn resolve_file_key(files: &FileMap, from_key: &str, rel: &str) -> Result<String> {
    let rel = rel
        .strip_suffix(".json")
        .ok_or_else(|| format_err!("file ref {rel:?} does not end in .json"))?;

    let mut stack: Vec<&str> = match from_key.rsplit_once('/') {
        Some((dir, _)) => dir.split('/').collect(),
        None => Vec::new(),
    };

    for segment in rel.split('/') {
        match segment {
            "." | "" => {}
            ".." => {
                stack.pop().ok_or_else(|| {
                    format_err!("ref {rel:?} escapes schema root from {from_key}")
                })?;
            }
            other => stack.push(other),
        }
    }

    let key = stack.join("/");
    if !files.contains_key(&key) {
        bail!("ref target {key:?} not found (from {from_key})");
    }
    Ok(key)
}
