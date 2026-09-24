//! Triage of every encoding in scope.

use std::collections::BTreeMap;
use std::fmt;

use anyhow::{Context, Result};
use mra::spec::{Class, Encoding, FieldSettings, InstFormSect, InstructionClass, Spec};

use crate::classify::{Classification, Outcome, classify_encoding};
use crate::support::Shape;

/// Reports whether an encoding on an instruction page is in scope.
fn in_scope(class: &Class, encoding: &Encoding) -> bool {
    class.doc_vars.get("isa") == Some("A64")
        && class.instruction_class() == Some("general")
        && class.arch_variant.is_none()
        && encoding.arch_variant.is_none()
}

/// A bucket grouping encodings by their triage outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bucket {
    /// An encoding that classifies.
    Classified,
    /// An encoding that does not classify, and the shape that stopped it.
    Unsupported(Shape),
}

impl Bucket {
    /// A short stable name, distinct for each bucket.
    pub fn label(self) -> &'static str {
        match self {
            Bucket::Classified => "classified",
            Bucket::Unsupported(shape) => shape.label(),
        }
    }
}

impl fmt::Display for Bucket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

impl From<&Outcome> for Bucket {
    fn from(outcome: &Outcome) -> Bucket {
        match outcome {
            Outcome::Classified(_) => Bucket::Classified,
            Outcome::Unsupported(unsupported) => Bucket::Unsupported(unsupported.reason.shape),
        }
    }
}

/// The triage of one encoding in scope.
#[derive(Debug)]
pub struct Entry<'a> {
    /// The page declaring the encoding.
    pub page: &'a InstFormSect,
    pub class: &'a Class,
    pub encoding: &'a Encoding,
    pub outcome: Outcome,
}

impl Entry<'_> {
    /// The triage bucket the encoding falls in.
    pub fn bucket(&self) -> Bucket {
        Bucket::from(&self.outcome)
    }
}

/// The triage of every encoding in scope.
#[derive(Debug)]
pub struct Triage<'a> {
    entries: Vec<Entry<'a>>,
}

impl<'a> Triage<'a> {
    /// Classify every encoding in scope.
    pub fn build(spec: &'a Spec) -> Result<Triage<'a>> {
        let mut entries = Vec::new();
        for page in &spec.inst_form_sects {
            // Skip alias pages, which rename an encoding rather than declaring one.
            let Some(instruction) = page.form.as_instruction() else {
                continue;
            };
            for InstructionClass { class, decode: _ } in &instruction.classes {
                for encoding in &class.encodings {
                    if !in_scope(class, encoding) {
                        continue;
                    }
                    let field_settings = FieldSettings::merge(
                        &class.reg_diagram.field_settings,
                        &encoding.field_settings,
                    )
                    .with_context(|| {
                        format!("merge encoding `{}` in class `{}`", encoding.name, class.id)
                    })?;
                    let outcome = classify_encoding(page, encoding, &field_settings)
                        .with_context(|| format!("classify encoding `{}`", encoding.name))?;
                    entries.push(Entry {
                        page,
                        class,
                        encoding,
                        outcome,
                    });
                }
            }
        }

        // Sort by encoding name, which is unique.
        entries.sort_unstable_by(|left, right| left.encoding.name.cmp(&right.encoding.name));
        Ok(Triage { entries })
    }

    /// Every encoding in scope, in encoding name order.
    pub fn entries(&self) -> &[Entry<'a>] {
        &self.entries
    }

    /// The bucket counts over the scope.
    pub fn coverage(&self) -> Coverage {
        self.entries.iter().collect()
    }

    /// The classification of each encoding that classifies.
    pub fn classified(&self) -> impl Iterator<Item = &Classification> {
        self.entries
            .iter()
            .filter_map(|entry| entry.outcome.as_classification())
    }
}

/// Coverage counts for each triage bucket.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Coverage {
    buckets: BTreeMap<Bucket, usize>,
}

impl Coverage {
    /// How many encodings were counted, over every bucket.
    pub fn total(&self) -> usize {
        self.buckets.values().sum()
    }

    /// The buckets holding at least one encoding.
    pub fn buckets(&self) -> &BTreeMap<Bucket, usize> {
        &self.buckets
    }
}

impl<'a, 'b> FromIterator<&'b Entry<'a>> for Coverage {
    fn from_iter<I: IntoIterator<Item = &'b Entry<'a>>>(entries: I) -> Coverage {
        let mut buckets: BTreeMap<Bucket, usize> = BTreeMap::new();
        for entry in entries {
            *buckets.entry(entry.bucket()).or_default() += 1;
        }
        Coverage { buckets }
    }
}
