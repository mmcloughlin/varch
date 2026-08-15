//! Specializing the whole architecture, and what comes of every encoding.
//!
//! Specialization either builds an encoding's semantics or reports the
//! construct it could not translate, so every encoding falls in exactly one
//! bucket. Walking the architecture once and keeping what came of each
//! encoding is what a coverage report counts, what the differential compares,
//! and what the corpus test checks.
//!
//! The population is the encodings instruction pages declare, which is what
//! [`crate::bind`] binds. An alias page renames an encoding rather than
//! carrying pseudocode of its own, so the encodings it declares are not here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use anyhow::{Context as _, Result};
use mra::spec::Spec;

use crate::bind::{self, Binding};
use crate::ir::Semantics;
use crate::specialize::{Outcome, Specializer};
use crate::support::Construct;

/// The bucket an encoding falls in.
///
/// Every encoding falls in exactly one, since specialization either builds its
/// semantics or names the construct that stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bucket {
    /// Specialization built the encoding's semantics.
    Semantics,
    /// Specialization met a construct it does not translate.
    Declined(Construct),
}

impl Bucket {
    /// A short stable name, distinct for each bucket.
    pub fn label(self) -> &'static str {
        match self {
            Bucket::Semantics => "semantics",
            Bucket::Declined(construct) => construct.label(),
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
            Outcome::Semantics(_) => Bucket::Semantics,
            Outcome::Unsupported(unsupported) => Bucket::Declined(unsupported.construct),
        }
    }
}

/// What specialization made of one encoding.
#[derive(Debug)]
pub struct Entry {
    /// The call the encoding's semantics were specialized from.
    pub binding: Binding,
    /// The architecture's own classification of the class declaring it, such
    /// as `general`.
    pub class: String,
    pub outcome: Outcome,
}

impl Entry {
    /// Returns the bucket the encoding falls in.
    pub fn bucket(&self) -> Bucket {
        Bucket::from(&self.outcome)
    }

    /// Returns the semantics specialization built, where it built any.
    pub fn semantics(&self) -> Option<&Semantics> {
        self.outcome.as_semantics()
    }
}

/// The architecture, specialized encoding by encoding, in encoding name order.
#[derive(Debug)]
pub struct Specialization {
    entries: Vec<Entry>,
}

impl Specialization {
    /// Specializes every encoding the architecture declares.
    ///
    /// A construct specialization declines is the encoding's outcome. Any
    /// other failure stops the walk and is returned, since it is a defect
    /// rather than a limit on what specialization covers.
    pub fn build(spec: &Spec, specializer: &Specializer<'_>) -> Result<Specialization> {
        let mut entries = Vec::new();
        for page in &spec.inst_form_sects {
            let Some(instruction) = page.form.as_instruction() else {
                continue;
            };
            for class in &instruction.classes {
                let classification = class
                    .class
                    .instruction_class()
                    .with_context(|| {
                        format!("class {} records no instruction class", class.class.id)
                    })?
                    .to_string();
                for binding in bind::class_bindings(page, instruction, class)? {
                    let outcome = specializer.specialize(&binding)?;
                    entries.push(Entry {
                        binding,
                        class: classification.clone(),
                        outcome,
                    });
                }
            }
        }

        // An encoding name is unique across the architecture, so ordering by it
        // is total, and two runs are comparable.
        entries.sort_unstable_by(|left, right| left.binding.encoding.cmp(&right.binding.encoding));
        Ok(Specialization { entries })
    }

    /// Returns every encoding, in encoding name order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Returns what specialization made of one encoding.
    pub fn entry(&self, encoding: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.binding.encoding == encoding)
    }

    /// Returns the encodings one classification covers.
    pub fn in_class<'a>(&'a self, class: &str) -> impl Iterator<Item = &'a Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.class == class)
    }

    /// Returns the classifications the architecture uses, in name order.
    pub fn classes(&self) -> BTreeSet<&str> {
        self.entries
            .iter()
            .map(|entry| entry.class.as_str())
            .collect()
    }

    /// Returns how many encodings fell in each bucket.
    pub fn coverage(&self) -> Coverage {
        self.entries.iter().collect()
    }
}

/// How many encodings fell in each bucket.
///
/// Collected from whichever entries the caller selects, so the whole
/// architecture and one classification are counted the same way.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Coverage {
    buckets: BTreeMap<Bucket, usize>,
}

impl Coverage {
    /// Returns how many encodings fell in one bucket.
    pub fn count(&self, bucket: Bucket) -> usize {
        self.buckets.get(&bucket).copied().unwrap_or(0)
    }

    /// Returns how many encodings were counted, over every bucket.
    pub fn total(&self) -> usize {
        self.buckets.values().sum()
    }

    /// Returns the buckets holding at least one encoding.
    pub fn buckets(&self) -> &BTreeMap<Bucket, usize> {
        &self.buckets
    }
}

impl<'a> FromIterator<&'a Entry> for Coverage {
    fn from_iter<I: IntoIterator<Item = &'a Entry>>(entries: I) -> Coverage {
        let mut buckets: BTreeMap<Bucket, usize> = BTreeMap::new();
        for entry in entries {
            *buckets.entry(entry.bucket()).or_default() += 1;
        }
        Coverage { buckets }
    }
}
