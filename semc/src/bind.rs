//! Binding an encoding's semantics to an ASL function call.
//!
//! An instruction class has one function, holding the pseudocode every encoding
//! of the class shares and taking the class's register diagram fields. An
//! encoding fixes some of those fields and leaves the rest to operands.
//! Therefore, the semantics of an encoding can be expressed as a call of the
//! instruction class's ASL function.  Some arguments are fixed by the encoding,
//! while some remain dependent on the operands.
//!
//! This module performs that binding, representing the semantics of an encoding
//! as a call of its class's function. Starting from this function call, we can
//! begin the process of specialization to produce concise ASL semantics.

use std::fmt;

use anyhow::{Context as _, Result, bail};
use num_bigint::BigUint;

use aslgen::func::{Param, Signature};
use mra::spec::{
    self, FieldSettings, InstFormSect, Instruction, InstructionClass, Pattern, Setting, Spec,
};

use crate::ir::{Expr, Field, Name, Ty};
use crate::value::{BitValue, Segment};

/// One encoding, bound into a call of the function its semantics lives in.
#[derive(Debug, Clone)]
pub struct Binding {
    pub encoding: Name,
    pub function: Name,
    /// One per parameter the function declares, in the order it takes them.
    pub args: Vec<Arg>,
}

/// One argument of the call: the bits the encoding fixes, and a named field
/// wherever it leaves them variable.
#[derive(Debug, Clone)]
pub struct Arg {
    /// The parameter this fills.
    pub name: Name,
    pub value: BitValue,
}

impl Binding {
    /// Bind one encoding into a call of its class's function.
    fn from_encoding(
        signature: &Signature,
        diagram: &FieldSettings,
        encoding: &spec::Encoding,
    ) -> Result<Binding> {
        let settings = FieldSettings::merge(diagram, &encoding.field_settings)?;
        Ok(Binding {
            encoding: encoding.name.clone(),
            function: signature.name.clone(),
            args: signature
                .params
                .iter()
                .map(|param| Arg::from_param(param, &settings))
                .collect::<Result<_>>()?,
        })
    }

    /// The fields the encoding leaves variable, which are its semantics'
    /// parameters.
    pub fn params(&self) -> Vec<Field> {
        self.args
            .iter()
            .flat_map(|arg| arg.value.segments())
            .filter_map(variable_field)
            .collect()
    }
}

impl fmt::Display for Binding {
    /// The encoding, then the call it stands for.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let args: Vec<String> = self.args.iter().map(ToString::to_string).collect();
        write!(
            f,
            "{} {}({})",
            self.encoding,
            self.function,
            args.join(", ")
        )
    }
}

impl Arg {
    /// The argument one parameter takes.
    fn from_param(param: &Param, settings: &FieldSettings) -> Result<Arg> {
        let setting = settings
            .field(&param.name)
            .with_context(|| format!("the diagram has no field named {}", param.name))?;
        let bits = fixed_bits(&setting.setting).with_context(|| format!("field {}", param.name))?;
        if bits.len() != param.width {
            bail!(
                "field {} settles {} bits where the parameter takes {}",
                param.name,
                bits.len(),
                param.width
            );
        }
        Ok(Arg {
            name: param.name.clone(),
            value: value(&param.name, &bits)?,
        })
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // A segment's literal fits the segment's width by construction, which
        // is the only way the conversion fails.
        let expr = self
            .value
            .clone()
            .into_expr()
            .expect("a bitvector value denotes an expression");
        write!(f, "{expr}")
    }
}

/// Bind every encoding the architecture declares outside the alias pages.
///
/// An alias page carries no pseudocode of its own, taking its meaning from the
/// encoding it renames.
pub fn bindings(spec: &Spec) -> Result<Vec<Binding>> {
    let mut bindings = Vec::new();
    for page in &spec.inst_form_sects {
        let Some(instruction) = page.form.as_instruction() else {
            continue;
        };
        bindings.extend(page_bindings(page, instruction)?);
    }
    Ok(bindings)
}

/// Bind every encoding one instruction page declares.
pub fn page_bindings(page: &InstFormSect, instruction: &Instruction) -> Result<Vec<Binding>> {
    let mut bindings = Vec::new();
    for class in &instruction.classes {
        bindings.extend(class_bindings(page, instruction, class)?);
    }
    Ok(bindings)
}

/// Bind every encoding one instruction class declares.
pub fn class_bindings(
    page: &InstFormSect,
    instruction: &Instruction,
    class: &InstructionClass,
) -> Result<Vec<Binding>> {
    let signature = Signature::from_class(page, instruction, class);
    let diagram = &class.class.reg_diagram.field_settings;
    let mut bindings = Vec::new();
    for encoding in &class.class.encodings {
        bindings.push(
            Binding::from_encoding(&signature, diagram, encoding)
                .with_context(|| format!("binding {}", encoding.name))?,
        );
    }
    Ok(bindings)
}

/// A literal for each run of bits the encoding fixes, a named field for each
/// run it leaves variable.
///
/// A run spanning the whole field takes the field's name. A shorter run takes
/// the field's name with the position it starts at, so that the runs of a
/// field the encoding partly fixes stay distinct.
fn value(field: &str, bits: &[Option<bool>]) -> Result<BitValue> {
    let mut parts = Vec::new();
    let mut low = bits.len();
    for run in bits.chunk_by(|left, right| left.is_some() == right.is_some()) {
        let width = u32::try_from(run.len()).context("a run of bits too long for a width")?;
        low -= run.len();
        parts.push(match fixed_value(run) {
            // Fixed value: return literal bits.
            Some(value) => BitValue::literal(value, width)?,
            // Entire field is variable: return a variable of the field's name.
            None if run.len() == bits.len() => variable_value(field, width)?,
            // Partial field: return a variable of the field's name and the run's low bit.
            None => variable_value(&format!("{field}_{low}"), width)?,
        });
    }
    Ok(BitValue::join(parts))
}

/// The value a run holds, where the encoding leaves it to the named field.
fn variable_value(name: &str, width: u32) -> Result<BitValue> {
    BitValue::from_expr(Expr::var(name, Ty::Bits(width)))
}

/// What a field setting fixes, bit by bit, most significant first.
///
/// A negated or absent pattern constrains the field without fixing any single
/// bit. A should-be bit is architecturally recommended but either value
/// decodes, so the semantics cannot assume it.
fn fixed_bits(setting: &Setting) -> Result<Vec<Option<bool>>> {
    Ok(match setting.pattern()? {
        Pattern::Mask(mask) => mask.bits.iter().map(spec::Bit::value).collect(),
        Pattern::Not(_) | Pattern::Any => vec![None; setting.width()],
    })
}

/// The value a run holds, where the encoding fixes every bit of it.
fn fixed_value(run: &[Option<bool>]) -> Option<BigUint> {
    run.iter().try_fold(BigUint::ZERO, |value, bit| {
        Some((value << 1u32) | BigUint::from(u8::from((*bit)?)))
    })
}

/// The field a variable segment stands for.
///
/// Binding writes each variable run as a named variable, so a segment holding
/// anything else is a literal.
fn variable_field(segment: &Segment) -> Option<Field> {
    let name = segment.as_var()?;
    Some(Field::new(name.clone(), Ty::Bits(segment.width())))
}
