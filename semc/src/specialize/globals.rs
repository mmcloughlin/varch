//! The global state the target profile fixes, as specialization reads it.
//!
//! Every specification means "starting from the state the profile fixes, this
//! encoding does X". Reading that state therefore folds to the value the
//! profile gives it, and writing it is a defect rather than a construct we
//! cannot translate.

use std::collections::HashMap;

use anyhow::{Context as _, Result, bail};

use asl::ast::{self, Bitfield, Identifier, Literal};
use asl::profile::{self, Settings, TargetState};
use asl::program::Program;

use crate::ir::{Access, BitRange, Expr, Ty};
use crate::value::{BitValue, Value};

/// The machine state the profile fixes, resolved against the program that
/// declares it.
///
/// Built before any encoding is specialized and never written after, so a
/// conditional arm has nothing to roll back.
#[derive(Debug)]
pub(super) struct FixedGlobals {
    known: HashMap<Identifier, Known>,
}

/// What is known of one piece of state, following how it is declared.
#[derive(Debug)]
enum Known {
    /// A value, whose unknown bits are symbolic segments.
    Value(Value),
    /// Values by field, for a collection, which has no value of its own.
    Fields(HashMap<Identifier, Value>),
}

impl FixedGlobals {
    /// The state the profile fixes, resolved against the program.
    pub(super) fn new(program: &Program, target: &TargetState) -> Result<FixedGlobals> {
        let mut known = HashMap::new();
        for (state, settings) in &target.states {
            let value =
                Known::new(program, state, settings).with_context(|| format!("setting {state}"))?;
            known.insert(state.clone(), value);
        }
        Ok(FixedGlobals { known })
    }

    /// The value an access reads, or none where it is not known.
    pub(super) fn read(&self, state: &str, access: &Access) -> Option<Value> {
        match (self.known.get(state)?, access) {
            (Known::Value(value), Access::Whole) => Some(value.clone()),
            // Fields join most significant first, and one that is not known
            // leaves the whole read symbolic.
            (Known::Fields(known), Access::Fields(fields)) => {
                let parts = fields
                    .iter()
                    .map(|field| known.get(field)?.as_bits().cloned())
                    .collect::<Option<Vec<_>>>()?;
                Some(Value::Bits(BitValue::join(parts)))
            }
            (Known::Value(_), Access::Fields(_)) | (Known::Fields(_), Access::Whole) => None,
        }
    }

    /// Reports whether an access names any state the profile fixes.
    pub(super) fn holds_any(&self, state: &str, access: &Access) -> bool {
        let Some(known) = self.known.get(state) else {
            return false;
        };
        match (known, access) {
            // Any part of a value is the value, and the whole of a collection
            // is every field of it.
            (Known::Value(_), _) | (Known::Fields(_), Access::Whole) => true,
            (Known::Fields(known), Access::Fields(fields)) => {
                fields.iter().any(|field| known.contains_key(field))
            }
        }
    }
}

impl Known {
    /// What the profile fixes of one piece of state.
    fn new(program: &Program, state: &str, settings: &Settings) -> Result<Known> {
        // A collection holds its fields by name, and anything else has a value.
        let ty = declared(program, state)?;
        let ast::Ty::Collection(fields) = ty else {
            return Known::from_value(program, state, ty, settings);
        };
        Known::from_collection(program, fields, settings)
    }

    /// The fields set on a collection, which has no value of its own.
    fn from_collection(
        program: &Program,
        fields: &[ast::Field],
        settings: &Settings,
    ) -> Result<Known> {
        let Settings::Fields(settings) = settings else {
            bail!("a collection is set one field at a time");
        };
        let mut values = HashMap::new();
        for (field, setting) in settings {
            let declared = fields
                .iter()
                .find(|declared| &declared.name == field)
                .with_context(|| format!("the collection has no field {field}"))?;
            let value = value_at(program, &setting.value, &declared.ty)
                .with_context(|| format!("setting {field}"))?;
            values.insert(field.clone(), value);
        }
        Ok(Known::Fields(values))
    }

    /// The value of state that has one, with each named field spliced into it.
    fn from_value(
        program: &Program,
        state: &str,
        ty: &ast::Ty,
        settings: &Settings,
    ) -> Result<Known> {
        let settings = match settings {
            Settings::Whole(setting) => {
                return Ok(Known::Value(value_at(program, &setting.value, ty)?));
            }
            Settings::Fields(settings) => settings,
        };

        // A field of a bitvector is a named slice, so each setting lands at the
        // bounds Arm's own declaration gives, over a symbolic read of the rest.
        let ast::Ty::Bits(width, bitfields) = ty else {
            bail!("{state} has no fields to set");
        };
        let mut bits = unknown(state, expr_as_u32(width)?)?;
        for (field, setting) in settings {
            let range = bitfield_range(bitfields, field)?;
            let set = bits_at(&setting.value.literal(program)?, range.width)
                .with_context(|| format!("setting {field}"))?;
            bits = bits.splice(range.offset, &set)?;
        }
        Ok(Known::Value(Value::Bits(bits)))
    }
}

/// A symbolic read of the whole of a piece of state, for a setting to splice
/// over.
fn unknown(state: &str, width: u32) -> Result<BitValue> {
    BitValue::from_expr(Expr::read(state, Access::Whole, Ty::Bits(width)))
}

/// The type a global is declared with, resolved through a name.
fn declared<'a>(program: &'a Program, state: &str) -> Result<&'a ast::Ty> {
    let global = program
        .global(state)
        .with_context(|| format!("the export declares no state {state}"))?;
    let ty = global
        .ty
        .as_ref()
        .with_context(|| format!("the export declares {state} with no type"))?;
    let ast::Ty::Named(named) = ty else {
        return Ok(ty);
    };
    program
        .named_type(named)
        .with_context(|| format!("the export declares no type {named}"))
}

/// The bits a named bitfield covers.
fn bitfield_range(bitfields: &[Bitfield], name: &str) -> Result<BitRange> {
    let bitfield = bitfields
        .iter()
        .find(|bitfield| bitfield.name() == name)
        .with_context(|| format!("the type declares no field {name}"))?;
    let [ast::Slice::Length(offset, width)] = bitfield.slices() else {
        bail!("{name} is not one run of bits");
    };
    Ok(BitRange::new(expr_as_u32(offset)?, expr_as_u32(width)?))
}

/// The value a setting names, at the type the declaration gives it.
fn value_at(program: &Program, value: &profile::Value, ty: &ast::Ty) -> Result<Value> {
    let literal = value.literal(program)?;
    match (&literal, ty) {
        (Literal::Bool(flag), ast::Ty::Bool) => Ok(Value::Bool(*flag)),
        (_, ast::Ty::Bits(width, _)) => Ok(Value::Bits(bits_at(&literal, expr_as_u32(width)?)?)),
        _ => bail!("a value that the declared type does not hold"),
    }
}

/// The bits a literal denotes at a width, rejecting any other value.
fn bits_at(literal: &Literal, width: u32) -> Result<BitValue> {
    let Literal::BitVector(bits) = literal else {
        bail!("a value that is not a bitvector");
    };
    let found = u32::try_from(bits.width()).context("a bitvector literal too wide to hold")?;
    if found != width {
        bail!("a {found}-bit value where {width} bits are declared");
    }
    BitValue::literal(bits.value(), width)
}

/// The number an expression writes literally.
fn expr_as_u32(expr: &ast::Expr) -> Result<u32> {
    let number = expr
        .as_int()
        .context("a width or bound the declaration does not write as a number")?;
    Ok(u32::try_from(number)?)
}
