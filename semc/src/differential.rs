//! The differential: an encoding's semantics against the pseudocode it came
//! from.
//!
//! Each instance runs twice from the same initial machine state: side a is
//! the class's own function with every field supplied, side b is the
//! encoding's semantics with only the fields the encoding leaves open. Both
//! sides run under the reference interpreter, so what is under test is
//! specialization and nothing else.

use anyhow::{Result, ensure};
use num_bigint::{BigRng09 as _, BigUint};
use rand::SeedableRng as _;
use rand::rngs::StdRng;

use asl::differential::{Comparison, Suite, Verdict};

use crate::bind::Binding;
use crate::ir::{Expr, Field, Name, Semantics};

/// One assignment of values to the fields an encoding leaves open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    /// One value per free field, in the order the semantics take them.
    pub fields: Vec<FieldValue>,
}

/// The value one field holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldValue {
    pub name: Name,
    pub value: BigUint,
}

impl Instance {
    /// The value held for a field.
    fn field_value(&self, name: &str) -> Option<&BigUint> {
        self.fields
            .iter()
            .find(|field| field.name == name)
            .map(|field| &field.value)
    }

    /// The arguments the class's own function takes.
    ///
    /// Each is the encoding's fixed bits with this instance's values filled
    /// into the runs it leaves open, so both sides see the same instruction
    /// word.
    fn class_arguments(&self, binding: &Binding) -> Result<Vec<Expr>> {
        binding
            .args
            .iter()
            .map(|arg| {
                arg.value
                    .substitute(|name| self.field_value(name).cloned())?
                    .into_expr()
            })
            .collect()
    }
}

/// Samples uniform instances, deterministically from a seed.
#[derive(Debug)]
pub struct Sampler {
    rng: StdRng,
}

impl Sampler {
    pub fn new(seed: u64) -> Sampler {
        Sampler {
            rng: StdRng::seed_from_u64(seed),
        }
    }

    /// Samples instances for the given fields.
    ///
    /// With no fields there is only one instance, whatever the count.
    pub fn sample(&mut self, params: &[Field], count: usize) -> Vec<Instance> {
        let count = if params.is_empty() { 1 } else { count };
        let mut instances = Vec::with_capacity(count);
        for _ in 0..count {
            instances.push(self.instance(params));
        }
        instances
    }

    /// One value for each field.
    fn instance(&mut self, params: &[Field]) -> Instance {
        let mut fields = Vec::with_capacity(params.len());
        for param in params {
            let width = param.ty.width().expect("a field is a bitvector");
            fields.push(FieldValue {
                name: param.name.clone(),
                value: self.random_bits(width),
            });
        }
        Instance { fields }
    }

    /// A uniform value of the given width.
    fn random_bits(&mut self, width: u32) -> BigUint {
        self.rng.random_biguint(u64::from(width))
    }
}

/// The comparison to run for one encoding.
#[derive(Debug)]
pub struct Case<'a> {
    pub semantics: &'a Semantics,
    pub binding: &'a Binding,
    pub instances: Vec<Instance>,
}

impl Case<'_> {
    /// The label one of this case's instances is compared under.
    fn label(&self, index: usize) -> String {
        format!("{}/{index}", self.semantics.encoding)
    }

    /// The instance a label names.
    fn instance_with_label(&self, label: &str) -> Option<&Instance> {
        self.instances
            .iter()
            .enumerate()
            .find(|(index, _)| self.label(*index) == label)
            .map(|(_, instance)| instance)
    }

    /// One comparison per instance: the class's function against the
    /// semantics.
    fn comparisons(&self) -> Result<Vec<Comparison>> {
        self.instances
            .iter()
            .enumerate()
            .map(|(index, instance)| self.comparison(index, instance))
            .collect()
    }

    /// The comparison one instance runs.
    fn comparison(&self, index: usize, instance: &Instance) -> Result<Comparison> {
        let arguments: Vec<String> = instance
            .class_arguments(self.binding)?
            .iter()
            .map(ToString::to_string)
            .collect();
        let fields = self.semantics_arguments(instance)?;
        Ok(Comparison {
            label: self.label(index),
            // An encoding the profile cannot execute cannot execute on any
            // of its instances.
            group: self.semantics.encoding.clone(),
            // Instance k of every encoding runs from machine state k.
            // Sharing states across encodings costs nothing, since a
            // comparison is only ever read against itself.
            state_index: index,
            a: format!("{}({})", self.binding.function, arguments.join(", ")),
            b: format!("{}({})", self.semantics.encoding, fields.join(", ")),
        })
    }

    /// The arguments the semantics take, which are the instance's own
    /// values.
    ///
    /// The two lists are built from one signature, so they pair up by
    /// position; the names are checked because nothing else enforces it.
    fn semantics_arguments(&self, instance: &Instance) -> Result<Vec<String>> {
        let mut fields = Vec::with_capacity(instance.fields.len());
        for (param, field) in self.semantics.params.iter().zip(&instance.fields) {
            ensure!(
                param.name == field.name,
                "{} takes {} where the instance holds {}",
                self.semantics.encoding,
                param.name,
                field.name
            );
            let width = param.ty.width().expect("a field is a bitvector");
            fields.push(Expr::bits(field.value.clone(), width)?.to_string());
        }
        Ok(fields)
    }
}

/// The encodings one differential run covers.
#[derive(Debug)]
pub struct Cases<'a> {
    cases: Vec<Case<'a>>,
}

impl<'a> Cases<'a> {
    pub fn new(cases: Vec<Case<'a>>) -> Cases<'a> {
        Cases { cases }
    }

    /// The suite comparing every case's semantics against its pseudocode.
    ///
    /// Each instance is labelled `encoding/index`.
    pub fn suite(&self) -> Result<Suite> {
        let declarations: Vec<String> = self
            .cases
            .iter()
            .map(|case| case.semantics.to_string())
            .collect();
        Ok(Suite {
            declarations: declarations.join("\n"),
            comparisons: self.comparisons()?,
        })
    }

    /// The instance a label names.
    pub fn instance_with_label(&self, label: &str) -> Option<&Instance> {
        self.cases
            .iter()
            .find_map(|case| case.instance_with_label(label))
    }

    /// Describes a disagreement, with the values that reproduce it.
    pub fn describe_verdict(&self, verdict: &Verdict) -> String {
        let mut lines = vec![format!(
            "{}: reference {:?}, semantics {:?}",
            verdict.label, verdict.a, verdict.b
        )];
        for difference in &verdict.differences {
            lines.push(format!(
                "  {}: reference {}, semantics {}",
                difference.slot, difference.a, difference.b
            ));
        }
        if let Some(instance) = self.instance_with_label(&verdict.label) {
            let fields: Vec<String> = instance
                .fields
                .iter()
                .map(|field| format!("{}={}", field.name, field.value))
                .collect();
            lines.push(format!("  on {}", fields.join(", ")));
        }
        lines.join("\n")
    }

    /// Every case's comparisons, in the order the cases were given.
    fn comparisons(&self) -> Result<Vec<Comparison>> {
        let mut comparisons = Vec::new();
        for case in &self.cases {
            comparisons.extend(case.comparisons()?);
        }
        Ok(comparisons)
    }
}
