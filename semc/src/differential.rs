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

use asl::differential::{Comparison, Suite};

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
    fn field(&self, name: &str) -> Option<&BigUint> {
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
    fn arguments(&self, binding: &Binding) -> Result<Vec<Expr>> {
        binding
            .args
            .iter()
            .map(|arg| {
                arg.value
                    .substitute(|name| self.field(name).cloned())?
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
                value: self.bits(width),
            });
        }
        Instance { fields }
    }

    /// A uniform value of the given width.
    fn bits(&mut self, width: u32) -> BigUint {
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

/// The suite comparing every case's semantics against its pseudocode.
///
/// Each instance is labelled `encoding/index`.
pub fn suite(cases: &[Case]) -> Result<Suite> {
    let declarations: Vec<String> = cases
        .iter()
        .map(|case| case.semantics.to_string())
        .collect();
    Ok(Suite {
        declarations: declarations.join("\n"),
        comparisons: comparisons(cases)?,
    })
}

/// One comparison per instance: the class's function against the
/// semantics.
fn comparisons(cases: &[Case]) -> Result<Vec<Comparison>> {
    let mut comparisons = Vec::new();
    for case in cases {
        for (index, instance) in case.instances.iter().enumerate() {
            let arguments: Vec<String> = instance
                .arguments(case.binding)?
                .iter()
                .map(ToString::to_string)
                .collect();
            let fields = case_fields(case, instance)?;
            comparisons.push(Comparison {
                label: format!("{}/{index}", case.semantics.encoding),
                // An encoding the profile cannot execute cannot execute on
                // any of its instances.
                group: case.semantics.encoding.clone(),
                // Instance k of every encoding runs from machine state k.
                // Sharing states across encodings costs nothing, since a
                // comparison is only ever read against itself.
                state_index: index,
                a: format!("{}({})", case.binding.function, arguments.join(", ")),
                b: format!("{}({})", case.semantics.encoding, fields.join(", ")),
            });
        }
    }
    Ok(comparisons)
}

/// The arguments the semantics take, which are the instance's own values.
///
/// The two lists are built from one signature, so they pair up by position;
/// the names are checked because nothing else enforces it.
fn case_fields(case: &Case, instance: &Instance) -> Result<Vec<String>> {
    let mut fields = Vec::with_capacity(instance.fields.len());
    for (param, field) in case.semantics.params.iter().zip(&instance.fields) {
        ensure!(
            param.name == field.name,
            "{} takes {} where the instance holds {}",
            case.semantics.encoding,
            param.name,
            field.name
        );
        let width = param.ty.width().expect("a field is a bitvector");
        fields.push(Expr::bits(field.value.clone(), width)?.to_string());
    }
    Ok(fields)
}
