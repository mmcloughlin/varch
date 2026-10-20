//! Specializing every encoding in the architecture.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use anyhow::{Context as _, Result};
use mra::spec::Spec;

use crate::bind::{self, Binding};
use crate::ir::Semantics;
use crate::specialize::{Outcome, Specializer};
use crate::support::Construct;

/// A bucket grouping encodings by their specialization outcome.
///
/// Every encoding falls in exactly one, since specialization either builds its
/// semantics, undefined or otherwise, or names the construct that stopped it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Bucket {
    /// An encoding specialization built semantics for.
    Semantics,
    /// An encoding whose semantics end undefined on every path.
    Undefined,
    /// An encoding specialization declined, and what stopped it.
    Declined(Construct),
}

impl Bucket {
    /// A short stable name, distinct for each bucket.
    pub fn label(self) -> &'static str {
        match self {
            Bucket::Semantics => "semantics",
            Bucket::Undefined => "undefined",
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
            Outcome::Semantics(semantics) if semantics.body.is_undefined() => Bucket::Undefined,
            Outcome::Semantics(_) => Bucket::Semantics,
            Outcome::Unsupported(unsupported) => Bucket::Declined(unsupported.construct),
        }
    }
}

/// The specialization of an encoding.
#[derive(Debug)]
pub struct Entry {
    /// The call the encoding's semantics were specialized from.
    pub binding: Binding,
    /// The architecture's classification of the encoding, such as `general`.
    pub class: String,
    pub outcome: Outcome,
}

impl Entry {
    /// The specialization bucket the encoding falls in.
    pub fn bucket(&self) -> Bucket {
        Bucket::from(&self.outcome)
    }

    /// The semantics specialization built, if any.
    pub fn semantics(&self) -> Option<&Semantics> {
        self.outcome.as_semantics()
    }
}

/// The specialization of every encoding the architecture declares.
#[derive(Debug)]
pub struct Specialization {
    entries: Vec<Entry>,
}

impl Specialization {
    /// Specialize every encoding the architecture declares.
    ///
    /// Alias pages are left out, since an alias renames an encoding rather
    /// than carrying pseudocode of its own. Declining a construct is an
    /// outcome rather than an error.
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

    /// Every encoding, in encoding name order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The semantics to specify.
    ///
    /// Every encoding in the `Semantics` bucket is specified. An encoding in
    /// `Undefined` is specified only where `module` has an entry for it: its
    /// specification says only that it traps, and an entry is what uses it.
    pub fn specified<'a>(
        &'a self,
        module: &'a isaspec::Module,
    ) -> impl Iterator<Item = &'a Semantics> {
        self.entries
            .iter()
            .filter_map(move |entry| match entry.bucket() {
                Bucket::Semantics => entry.semantics(),
                Bucket::Undefined if module.has_entry(&entry.binding.encoding) => entry.semantics(),
                Bucket::Undefined | Bucket::Declined(_) => None,
            })
    }

    pub fn entry(&self, encoding: &str) -> Option<&Entry> {
        self.entries
            .iter()
            .find(|entry| entry.binding.encoding == encoding)
    }

    /// The encoding specializations for one instruction class.
    pub fn in_class<'a>(&'a self, class: &str) -> impl Iterator<Item = &'a Entry> {
        self.entries
            .iter()
            .filter(move |entry| entry.class == class)
    }

    /// The instruction classes the architecture uses, in name order.
    pub fn classes(&self) -> BTreeSet<&str> {
        self.entries
            .iter()
            .map(|entry| entry.class.as_str())
            .collect()
    }

    /// The bucket counts over the whole architecture.
    pub fn coverage(&self) -> Coverage {
        self.entries.iter().collect()
    }
}

/// Coverage counts for each specialization bucket.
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

impl<'a> FromIterator<&'a Entry> for Coverage {
    fn from_iter<I: IntoIterator<Item = &'a Entry>>(entries: I) -> Coverage {
        let mut buckets: BTreeMap<Bucket, usize> = BTreeMap::new();
        for entry in entries {
            *buckets.entry(entry.bucket()).or_default() += 1;
        }
        Coverage { buckets }
    }
}
