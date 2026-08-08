//! Evaluating an operation in the value domain.
//!
//! Where the operands are known, the result is evaluated concretely.  When
//! values are partially known, the result may still be concrete if operator
//! identities apply. Otherwise, the expression may be left unevaluated.

// Apply strict enum matching to help ensure full case coverage.
#![deny(clippy::wildcard_enum_match_arm)]

use anyhow::{Context as _, Result, anyhow, bail};
use num_bigint::{BigInt, BigUint};
use num_integer::Integer as _;

use crate::boundary::Primitive;
use crate::ir::{Binop, BitRange, Expr, Ty, Unop};
use crate::value::{BitValue, Fill, Value};

/// The value a unary operation evaluates to.
pub fn unop(ty: Ty, op: Unop, value: Value) -> Result<Value> {
    if let Some(value) = evaluate_unop(op, &value)? {
        return Ok(value);
    }
    Value::from_expr(Expr::unop(ty, op, value.into_expr()?))
}

/// The value a binary operation evaluates to.
pub fn binop(ty: Ty, op: Binop, left: Value, right: Value) -> Result<Value> {
    if let Some(value) = evaluate_binop(op, &left, &right)? {
        return Ok(value);
    }
    Value::from_expr(Expr::binop(ty, op, left.into_expr()?, right.into_expr()?))
}

/// The types an operator is applied to.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Operands {
    left: Ty,
    right: Ty,
}

impl Operands {
    fn of(left: &Value, right: &Value) -> Operands {
        Operands {
            left: left.ty(),
            right: right.ty(),
        }
    }

    fn same_kind(&self) -> bool {
        self.left.same_kind(&self.right)
    }
}

/// The operators ASL applies to two integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IntOp {
    Add,
    Sub,
    Mul,
    Div,
    Divrm,
    Mod,
    Shl,
    Shr,
    Pow,
    Lt,
    Le,
    Gt,
    Ge,
}

/// The operators ASL applies to two booleans.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BoolOp {
    Band,
    Bor,
    Impl,
    Beq,
}

/// The operators ASL applies to two bitvectors of one width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BitsOp {
    Add,
    Sub,
    And,
    Or,
    Xor,
}

/// Equality, which ASL writes over every type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Equality {
    Eq,
    Ne,
}

/// What an operator resolves to once its operand types are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Operation {
    Int(IntOp),
    Bool(BoolOp),
    Bits(BitsOp),
    /// A bitvector and an integer, which ASL allows for addition and
    /// subtraction and takes modulo the bitvector's width.
    BitsInt(BitsOp),
    Equality(Equality),
}

impl Operation {
    /// Whether the operand types are the ones this operation applies to.
    fn accepts(self, operands: &Operands) -> bool {
        match (self, &operands.left, &operands.right) {
            (Operation::Int(_), Ty::Int(_), Ty::Int(_))
            | (Operation::Bool(_), Ty::Bool, Ty::Bool)
            | (Operation::BitsInt(_), Ty::Bits(_), Ty::Int(_)) => true,
            (Operation::Bits(_), Ty::Bits(left), Ty::Bits(right)) => left == right,
            (Operation::Equality(_), ..) => operands.same_kind(),
            _ => false,
        }
    }
}

/// The operand types ASL applies an operator to.
#[derive(Debug, Clone, Copy)]
enum Signature {
    /// An operator with one operand type.
    Mono(Operation),
    /// Addition and subtraction, which ASL applies to two integers, to two
    /// bitvectors, and to a bitvector with an integer on its right.
    Additive { int: IntOp, bits: BitsOp },
}

impl Signature {
    fn int(op: IntOp) -> Signature {
        Signature::Mono(Operation::Int(op))
    }

    fn boolean(op: BoolOp) -> Signature {
        Signature::Mono(Operation::Bool(op))
    }

    fn bits(op: BitsOp) -> Signature {
        Signature::Mono(Operation::Bits(op))
    }

    fn equality(op: Equality) -> Signature {
        Signature::Mono(Operation::Equality(op))
    }

    fn additive(int: IntOp, bits: BitsOp) -> Signature {
        Signature::Additive { int, bits }
    }
}

/// The operand types ASL allows for each operator.
///
/// The bitwise operators are the bitvector ones and the boolean connectives
/// the boolean ones, so `And` and `Band` are separate operators rather than
/// one over two types.
fn signature(op: Binop) -> Signature {
    match op {
        Binop::Add => Signature::additive(IntOp::Add, BitsOp::Add),
        Binop::Sub => Signature::additive(IntOp::Sub, BitsOp::Sub),
        Binop::Mul => Signature::int(IntOp::Mul),
        Binop::Div => Signature::int(IntOp::Div),
        Binop::Divrm => Signature::int(IntOp::Divrm),
        Binop::Mod => Signature::int(IntOp::Mod),
        Binop::Shl => Signature::int(IntOp::Shl),
        Binop::Shr => Signature::int(IntOp::Shr),
        Binop::Pow => Signature::int(IntOp::Pow),
        Binop::Lt => Signature::int(IntOp::Lt),
        Binop::Le => Signature::int(IntOp::Le),
        Binop::Gt => Signature::int(IntOp::Gt),
        Binop::Ge => Signature::int(IntOp::Ge),
        Binop::And => Signature::bits(BitsOp::And),
        Binop::Or => Signature::bits(BitsOp::Or),
        Binop::Xor => Signature::bits(BitsOp::Xor),
        Binop::Band => Signature::boolean(BoolOp::Band),
        Binop::Bor => Signature::boolean(BoolOp::Bor),
        Binop::Impl => Signature::boolean(BoolOp::Impl),
        Binop::Beq => Signature::boolean(BoolOp::Beq),
        Binop::Eq => Signature::equality(Equality::Eq),
        Binop::Ne => Signature::equality(Equality::Ne),
    }
}

/// The operation an operator applied to two types is.
///
/// Nothing resolves for operand types ASL does not allow, which is a defect
/// rather than a value.
fn resolve(op: Binop, operands: &Operands) -> Option<Operation> {
    match signature(op) {
        Signature::Mono(operation) => operation.accepts(operands).then_some(operation),
        Signature::Additive { int, bits } => match (&operands.left, &operands.right) {
            (Ty::Int(_), Ty::Int(_)) => Some(Operation::Int(int)),
            (Ty::Bits(left), Ty::Bits(right)) if left == right => Some(Operation::Bits(bits)),
            // ASL puts the integer on the right only.
            (Ty::Bits(_), Ty::Int(_)) => Some(Operation::BitsInt(bits)),
            _ => None,
        },
    }
}

fn evaluate_unop(op: Unop, value: &Value) -> Result<Option<Value>> {
    match (op, value.ty()) {
        (Unop::Bnot, Ty::Bool) => Ok(value.as_bool().map(|flag| Value::Bool(!flag))),
        (Unop::Neg, Ty::Int(_)) => Ok(value.as_int().map(|number| Value::Int(-number))),
        (Unop::Not, Ty::Bits(_)) => Ok(value
            .as_bits()
            .and_then(BitValue::complement)
            .map(Value::Bits)),
        (op, _) => bail!("the operator {op:?} applied to {}", value.ty()),
    }
}

fn evaluate_binop(op: Binop, left: &Value, right: &Value) -> Result<Option<Value>> {
    let resolved = resolve(op, &Operands::of(left, right)).with_context(|| {
        format!(
            "the operator {op:?} applied to {} and {}",
            left.ty(),
            right.ty()
        )
    })?;
    match resolved {
        Operation::Int(op) => int_operands(op, left, right),
        Operation::Bool(op) => Ok(bool_operands(op, left, right)),
        Operation::Bits(op) => bits_operands(op, left, right),
        Operation::BitsInt(op) => mixed_operands(op, left, right),
        Operation::Equality(op) => Ok(compare(op, left, right)),
    }
}

/// Equality, which decides on part-known values.
///
/// The rule specialization most depends on, since a decode branches by
/// comparing a field against a pattern.
fn compare(op: Equality, left: &Value, right: &Value) -> Option<Value> {
    let same = left.agrees(right)?;
    Some(Value::Bool(match op {
        Equality::Eq => same,
        Equality::Ne => !same,
    }))
}

fn int_operands(op: IntOp, left: &Value, right: &Value) -> Result<Option<Value>> {
    if let Some(value) = int_identities(op, left, right) {
        return Ok(Some(value));
    }
    match (left.as_int(), right.as_int()) {
        (Some(left), Some(right)) => integers(op, left, right).map(Some),
        _ => Ok(None),
    }
}

fn bool_operands(op: BoolOp, left: &Value, right: &Value) -> Option<Value> {
    if let Some(value) = bool_identities(op, left, right) {
        return Some(value);
    }
    match (left.as_bool(), right.as_bool()) {
        (Some(left), Some(right)) => Some(booleans(op, left, right)),
        _ => None,
    }
}

fn bits_operands(op: BitsOp, left: &Value, right: &Value) -> Result<Option<Value>> {
    if let Some(value) = bits_identities(op, left, right) {
        return Ok(Some(value));
    }
    let (Some(left), Some(right)) = (left.as_bits(), right.as_bits()) else {
        return Ok(None);
    };
    let (Some(left_value), Some(right_value)) = (left.to_uint(), right.to_uint()) else {
        return Ok(None);
    };
    bitvectors(op, &left_value, &right_value, left.width()).map(Some)
}

/// An operator on a bitvector and an integer.
///
/// The integer counts modulo the width, so widening it to the bitvector's own
/// width leaves the same answer and the two-bitvector rules apply.
fn mixed_operands(op: BitsOp, left: &Value, right: &Value) -> Result<Option<Value>> {
    let (Some(bits), Some(number)) = (left.as_bits(), right.as_int()) else {
        return Ok(None);
    };
    let widened = Value::Bits(BitValue::wrapping(number, bits.width()));
    bits_operands(op, left, &widened)
}

/// What a boolean operator comes to from one operand alone.
///
/// Where a rejection guard is half decided, this is what settles it rather
/// than leaving a `TRUE &&` in front of the rest.
fn bool_identities(op: BoolOp, left: &Value, right: &Value) -> Option<Value> {
    let known = (left.as_bool(), right.as_bool());
    match op {
        BoolOp::Band => match known {
            (Some(false), _) | (_, Some(false)) => Some(Value::Bool(false)),
            (Some(true), _) => Some(right.clone()),
            (_, Some(true)) => Some(left.clone()),
            _ => None,
        },
        BoolOp::Bor => match known {
            (Some(true), _) | (_, Some(true)) => Some(Value::Bool(true)),
            (Some(false), _) => Some(right.clone()),
            (_, Some(false)) => Some(left.clone()),
            _ => None,
        },
        BoolOp::Impl => match known {
            (Some(false), _) | (_, Some(true)) => Some(Value::Bool(true)),
            (Some(true), _) => Some(right.clone()),
            _ => None,
        },
        // An equivalence with one side known is that side's value or its
        // negation, and a negation is not an operand to hand back.
        BoolOp::Beq => None,
    }
}

/// Whether a value is a known integer of a given size.
fn holds(value: &Value, number: u32) -> bool {
    value
        .as_int()
        .is_some_and(|held| *held == BigInt::from(number))
}

/// What an integer operator comes to from a zero or a one on one side.
fn int_identities(op: IntOp, left: &Value, right: &Value) -> Option<Value> {
    match op {
        IntOp::Mul if holds(left, 0) || holds(right, 0) => Some(Value::Int(BigInt::ZERO)),
        IntOp::Mul if holds(left, 1) => Some(right.clone()),
        IntOp::Mul if holds(right, 1) => Some(left.clone()),
        IntOp::Add if holds(left, 0) => Some(right.clone()),
        IntOp::Add | IntOp::Sub | IntOp::Shl | IntOp::Shr if holds(right, 0) => Some(left.clone()),
        IntOp::Add
        | IntOp::Sub
        | IntOp::Mul
        | IntOp::Div
        | IntOp::Divrm
        | IntOp::Mod
        | IntOp::Shl
        | IntOp::Shr
        | IntOp::Pow
        | IntOp::Lt
        | IntOp::Le
        | IntOp::Gt
        | IntOp::Ge => None,
    }
}

/// What a bitvector operator comes to from all zeros or all ones on one
/// side.
///
/// Yielding an operand back is what keeps its segments. Wrapping it in an
/// operator instead leaves one opaque segment, and a later slice or comparison
/// of the result no longer evaluates.
fn bits_identities(op: BitsOp, left: &Value, right: &Value) -> Option<Value> {
    let (left_bits, right_bits) = (left.as_bits()?, right.as_bits()?);
    if left_bits.width() != right_bits.width() {
        return None;
    }
    let width = left_bits.width();
    let (left_fill, right_fill) = (left_bits.fill(), right_bits.fill());
    match op {
        BitsOp::And => match (left_fill, right_fill) {
            // All zeros is the answer, and all ones leaves the other operand.
            (Some(Fill::Zeros), _) | (_, Some(Fill::Zeros)) => {
                Some(Value::Bits(BitValue::zeros(width)))
            }
            (Some(Fill::Ones), _) => Some(right.clone()),
            (_, Some(Fill::Ones)) => Some(left.clone()),
            _ => None,
        },
        BitsOp::Or => match (left_fill, right_fill) {
            // All ones is the answer, and all zeros leaves the other operand.
            (Some(Fill::Ones), _) | (_, Some(Fill::Ones)) => {
                Some(Value::Bits(BitValue::ones(width)))
            }
            (Some(Fill::Zeros), _) => Some(right.clone()),
            (_, Some(Fill::Zeros)) => Some(left.clone()),
            _ => None,
        },
        // All zeros leaves the other operand of either.
        BitsOp::Xor | BitsOp::Add => match (left_fill, right_fill) {
            (Some(Fill::Zeros), _) => Some(right.clone()),
            (_, Some(Fill::Zeros)) => Some(left.clone()),
            _ => None,
        },
        // Zeros minus a value is its negation, so only the right operand of a
        // subtraction drops out.
        BitsOp::Sub => match right_fill {
            Some(Fill::Zeros) => Some(left.clone()),
            _ => None,
        },
    }
}

/// A distance to shift an integer by, which has to fit a machine word.
fn distance(places: &BigInt) -> Result<u32> {
    u32::try_from(places).map_err(|_| anyhow!("shifting by {places} places"))
}

fn divisor(value: &BigInt) -> Result<()> {
    if *value == BigInt::ZERO {
        bail!("the pseudocode divides by zero");
    }
    Ok(())
}

fn integers(op: IntOp, left: &BigInt, right: &BigInt) -> Result<Value> {
    Ok(match op {
        IntOp::Add => Value::Int(left + right),
        IntOp::Sub => Value::Int(left - right),
        IntOp::Mul => Value::Int(left * right),
        IntOp::Div => {
            divisor(right)?;
            if !left.is_multiple_of(right) {
                bail!("exact division of {left} by {right} does not divide");
            }
            Value::Int(left / right)
        }
        IntOp::Divrm => {
            divisor(right)?;
            Value::Int(left.div_floor(right))
        }
        IntOp::Mod => {
            divisor(right)?;
            Value::Int(left.mod_floor(right))
        }
        IntOp::Shl => Value::Int(left << distance(right)?),
        IntOp::Shr => Value::Int(left >> distance(right)?),
        IntOp::Pow => {
            let exponent =
                u32::try_from(right).map_err(|_| anyhow!("raising to the power {right}"))?;
            Value::Int(left.pow(exponent))
        }
        IntOp::Lt => Value::Bool(left < right),
        IntOp::Le => Value::Bool(left <= right),
        IntOp::Gt => Value::Bool(left > right),
        IntOp::Ge => Value::Bool(left >= right),
    })
}

#[expect(
    clippy::fn_params_excessive_bools,
    reason = "the truth values the operator is applied to, not flags"
)]
fn booleans(op: BoolOp, left: bool, right: bool) -> Value {
    Value::Bool(match op {
        BoolOp::Band => left && right,
        BoolOp::Bor => left || right,
        BoolOp::Impl => !left || right,
        BoolOp::Beq => left == right,
    })
}

/// A bitvector operator over known bits, whose arithmetic wraps at the width.
fn bitvectors(op: BitsOp, left: &BigUint, right: &BigUint, width: u32) -> Result<Value> {
    let modulus = BigUint::ONE << width;
    let value = match op {
        BitsOp::And => left & right,
        BitsOp::Or => left | right,
        BitsOp::Xor => left ^ right,
        BitsOp::Add => (left + right) % modulus,
        BitsOp::Sub => (left + &modulus - right) % modulus,
    };
    Value::bits(value, width)
}

/// One call to a primitive, as specialization met it.
struct Application<'a> {
    op: Primitive,
    params: &'a [BigInt],
    args: &'a [Value],
}

impl Application<'_> {
    /// A width parameter, which the type checker resolved to an integer.
    fn width(&self, index: usize) -> Result<u32> {
        let name = self.op.name();
        let param = self.params.get(index).with_context(|| {
            format!("{name} takes a width parameter and was called without one")
        })?;
        u32::try_from(param).map_err(|_| anyhow!("{name} at a width of {param}"))
    }

    fn bits(&self, index: usize) -> Option<&BitValue> {
        self.args.get(index)?.as_bits()
    }

    fn int(&self, index: usize) -> Option<&BigInt> {
        self.args.get(index)?.as_int()
    }

    fn flag(&self, index: usize) -> Option<bool> {
        self.args.get(index)?.as_bool()
    }

    /// Two integer arguments, when both are known.
    fn pair(&self) -> Option<(&BigInt, &BigInt)> {
        Some((self.int(0)?, self.int(1)?))
    }

    /// The unsigned value of a bitvector argument, when it is known.
    fn known(&self, index: usize) -> Option<BigUint> {
        self.bits(index)?.to_uint()
    }
}

/// The value a primitive evaluates to, if enough is known.
///
/// The standard library defines the extensions, shifts and rotations by
/// slicing and joining, which is what a bitvector value already is, so those
/// evaluate whatever bits it holds. The rest need the bits themselves.
pub fn primitive(op: Primitive, params: &[BigInt], args: &[Value]) -> Result<Option<Value>> {
    let call = Application { op, params, args };
    Ok(match op {
        Primitive::Zeros => Some(Value::Bits(BitValue::zeros(call.width(0)?))),
        Primitive::Ones => Some(Value::Bits(BitValue::ones(call.width(0)?))),
        Primitive::Len => call.bits(0).map(|bits| Value::Int(bits.width().into())),
        Primitive::ZeroExtend => zero_extend(&call)?,
        Primitive::SignExtend => sign_extend(&call)?,
        Primitive::Extend => extend(&call)?,
        Primitive::Lsl => shift(&call, BitValue::shift_left)?,
        Primitive::Lsr => shift(&call, BitValue::shift_right)?,
        Primitive::Asr => shift_arithmetic(&call)?,
        Primitive::Ror => rotate(&call)?,
        Primitive::UInt => call.known(0).map(|value| Value::Int(value.into())),
        Primitive::SInt => call.bits(0).and_then(BitValue::to_int).map(Value::Int),
        Primitive::IsZero => is_fill(&call, Fill::Zeros),
        Primitive::IsOnes => is_fill(&call, Fill::Ones),
        Primitive::IsZeroBit => match call.known(0) {
            Some(value) => Some(Value::bits(u8::from(value == BigUint::ZERO), 1)?),
            None => None,
        },
        Primitive::BitCount => call
            .known(0)
            .map(|value| Value::Int(value.count_ones().into())),
        Primitive::HighestSetBit | Primitive::HighestSetBitNz => highest_set_bit(&call)?,
        Primitive::LowestSetBit | Primitive::LowestSetBitNz => lowest_set_bit(&call)?,
        Primitive::Abs => call
            .int(0)
            .map(|number| Value::Int(number.magnitude().clone().into())),
        Primitive::Min => call
            .pair()
            .map(|(left, right)| Value::Int(left.min(right).clone())),
        Primitive::Max => call
            .pair()
            .map(|(left, right)| Value::Int(left.max(right).clone())),
        Primitive::Replicate => replicate(&call)?,
        Primitive::Reverse => reverse(&call)?,
        // Both dispatch over the values their arguments can take, which is why
        // they are calls in the first place.
        Primitive::DecodeBitMasks | Primitive::ExtendReg => None,
    })
}

/// A zero extension, which pads with zeros whatever the value holds.
fn zero_extend(call: &Application) -> Result<Option<Value>> {
    let target = call.width(0)?;
    let Some(bits) = call.bits(0) else {
        return Ok(None);
    };
    Ok(Some(Value::Bits(bits.extend(target, Fill::Zeros)?)))
}

/// A sign extension, which needs the top bit and nothing more.
fn sign_extend(call: &Application) -> Result<Option<Value>> {
    let target = call.width(0)?;
    let Some(bits) = call.bits(0) else {
        return Ok(None);
    };
    extend_sign(target, bits)
}

fn extend_sign(target: u32, bits: &BitValue) -> Result<Option<Value>> {
    let Some(top) = bits.top_bit() else {
        return Ok(None);
    };
    let fill = if top { Fill::Ones } else { Fill::Zeros };
    Ok(Some(Value::Bits(bits.extend(target, fill)?)))
}

/// An extension whose sign an argument chooses.
fn extend(call: &Application) -> Result<Option<Value>> {
    match call.flag(1) {
        Some(true) => zero_extend(call),
        Some(false) => sign_extend(call),
        None => Ok(None),
    }
}

/// A shift amount the encoding settled, which the reference asserts is not
/// negative.
///
/// Saturating at the width loses nothing, since every shift past it leaves the
/// same result as one at it.
fn places(amount: &BigInt, width: u32) -> Result<u32> {
    if *amount < BigInt::ZERO {
        bail!("a shift by {amount} places");
    }
    Ok(u32::try_from(amount).unwrap_or(u32::MAX).min(width))
}

fn shift(call: &Application, by: fn(&BitValue, u32) -> Result<BitValue>) -> Result<Option<Value>> {
    let (Some(bits), Some(amount)) = (call.bits(0), call.int(1)) else {
        return Ok(None);
    };
    let shifted = by(bits, places(amount, bits.width())?)?;
    Ok(Some(Value::Bits(shifted)))
}

/// An arithmetic right shift, which is a sign extension of a slice.
fn shift_arithmetic(call: &Application) -> Result<Option<Value>> {
    let (Some(bits), Some(amount)) = (call.bits(0), call.int(1)) else {
        return Ok(None);
    };
    let width = bits.width();
    // The reference stops the amount one short of the width, so the sign
    // repeats rather than the result emptying however far it shifts.
    let dropped = places(amount, width)?.min(width.saturating_sub(1));
    let kept = bits.slice(BitRange::new(dropped, width - dropped))?;
    extend_sign(width, &kept)
}

/// A rotation, whose amount counts modulo the width rather than saturating.
fn rotate(call: &Application) -> Result<Option<Value>> {
    let (Some(bits), Some(amount)) = (call.bits(0), call.int(1)) else {
        return Ok(None);
    };
    if *amount < BigInt::ZERO {
        bail!("a rotation by {amount} places");
    }
    let width = bits.width();
    if width == 0 {
        return Ok(Some(Value::Bits(bits.clone())));
    }
    let turned = amount.mod_floor(&BigInt::from(width));
    let turned = u32::try_from(&turned).expect("a remainder is below the width");
    Ok(Some(Value::Bits(bits.rotate(turned)?)))
}

/// Whether a known value is all zeros, or all ones.
fn is_fill(call: &Application, fill: Fill) -> Option<Value> {
    let bits = call.bits(0)?;
    if !bits.is_literal() {
        return None;
    }
    Some(Value::Bool(bits.fill() == Some(fill)))
}

/// The position of the highest set bit, or minus one where there is none.
fn highest_set_bit(call: &Application) -> Result<Option<Value>> {
    let Some(value) = call.known(0) else {
        return Ok(None);
    };
    if value == BigUint::ZERO {
        return unset(call.op, BigInt::from(-1));
    }
    Ok(Some(Value::Int((value.bits() - 1).into())))
}

/// The position of the lowest set bit, or the width where there is none.
fn lowest_set_bit(call: &Application) -> Result<Option<Value>> {
    let (Some(bits), Some(value)) = (call.bits(0), call.known(0)) else {
        return Ok(None);
    };
    match value.trailing_zeros() {
        Some(index) => Ok(Some(Value::Int(index.into()))),
        None => unset(call.op, bits.width().into()),
    }
}

/// What a set-bit primitive evaluates to for a value with no bit set.
///
/// The `NZ` forms assert there is one, so reaching this is a defect rather
/// than a position.
fn unset(op: Primitive, position: BigInt) -> Result<Option<Value>> {
    if let Primitive::HighestSetBitNz | Primitive::LowestSetBitNz = op {
        bail!("{} of a value with no bit set", op.name());
    }
    Ok(Some(Value::Int(position)))
}

/// A value repeated to fill a width.
///
/// Only a known value, since copies of a part-known one would trade the call
/// for as many segments as there are elements.
fn replicate(call: &Application) -> Result<Option<Value>> {
    let target = call.width(0)?;
    let Some(bits) = call.bits(0).filter(|bits| bits.is_literal()) else {
        return Ok(None);
    };
    Ok(Some(Value::Bits(bits.replicate(target)?)))
}

/// A value with the order of its elements reversed, on the same terms.
fn reverse(call: &Application) -> Result<Option<Value>> {
    let (Some(bits), Some(size)) = (call.bits(0).filter(|bits| bits.is_literal()), call.int(1))
    else {
        return Ok(None);
    };
    let element =
        u32::try_from(size).map_err(|_| anyhow!("reversing in elements of {size} bits"))?;
    Ok(Some(Value::Bits(bits.reverse(element)?)))
}

#[cfg(test)]
mod tests {
    use super::{binop, primitive};
    use crate::boundary::Primitive;
    use crate::ir::{Binop, Expr, Ty};
    use crate::value::{BitValue, Value};
    use num_bigint::BigInt;

    fn bits(value: u32, width: u32) -> Value {
        Value::bits(value, width).expect("fits")
    }

    /// A bitvector the encoding leaves entirely to the operand.
    fn dynamic_bits(name: &str, width: u32) -> Value {
        Value::from_expr(Expr::var(name, Ty::Bits(width))).expect("a bitvector")
    }

    /// A four-bit value whose top two bits are `10` and whose low two the
    /// encoding does not decide.
    fn part_known() -> Value {
        Value::Bits(BitValue::join([
            BitValue::literal(0b10u32, 2).expect("fits"),
            BitValue::from_expr(Expr::var("imm2", Ty::Bits(2))).expect("a bitvector"),
        ]))
    }

    fn evaluate(op: Binop, left: Value, right: Value) -> Value {
        binop(Ty::Bool, op, left, right).expect("no error")
    }

    #[test]
    fn test_known_bit_settles_comparison() {
        // The top bits differ, so the values differ whatever the rest holds.
        assert_eq!(
            evaluate(Binop::Eq, part_known(), bits(0b0100, 4)),
            Value::Bool(false)
        );
        // The top bits agree and the low ones are not known, so nothing is
        // settled.
        let residual = evaluate(Binop::Eq, part_known(), bits(0b1000, 4));
        assert!(!residual.is_known(), "{residual:?}");
    }

    /// A comparison the reference rejects is a defect rather than a value.
    #[test]
    fn test_unequal_widths() {
        let err = binop(Ty::Bool, Binop::Eq, bits(0, 4), bits(0, 5)).expect_err("ill typed");
        let reported = format!("{err:#}");
        assert!(reported.contains("bits(4) and bits(5)"), "{reported}");
    }

    /// Two integers an operator takes together rarely carry the same
    /// constraint, so comparing them looks past it.
    #[test]
    fn test_integers_of_different_constraints() {
        let compared = evaluate(Binop::Eq, Value::int(3), Value::int(7));
        assert_eq!(compared, Value::Bool(false));
    }

    /// Values of two named types cannot be compared, which the operand types
    /// carry rather than erase.
    #[test]
    fn test_unrelated_named_types() {
        let left = Value::Symbolic(Expr::var("a", Ty::Named("MemOp".to_string())));
        let right = Value::Symbolic(Expr::var("b", Ty::Named("AccType".to_string())));
        let err = binop(Ty::Bool, Binop::Eq, left, right).expect_err("ill typed");
        let reported = format!("{err:#}");
        assert!(reported.contains("MemOp"), "{reported}");
    }

    /// ASL's `AND` is bitwise and its `&&` is boolean, over separate types.
    #[test]
    fn test_bitwise_and_boolean_and_differ() {
        let bitwise = binop(Ty::Bits(4), Binop::And, bits(0b1100, 4), bits(0b1010, 4));
        assert_eq!(bitwise.expect("no error"), bits(0b1000, 4));
        assert_eq!(
            evaluate(Binop::Band, Value::Bool(true), Value::Bool(false)),
            Value::Bool(false)
        );
        // The bitwise operator has no boolean form, so applying it to two
        // booleans is ill typed rather than merely unevaluated.
        let err = binop(Ty::Bool, Binop::And, Value::Bool(true), Value::Bool(true));
        let err = err.expect_err("ill typed");
        assert!(format!("{err:#}").contains("applied to"), "{err:#}");
    }

    /// Zeros minus a value is its negation, so only the right operand of a
    /// subtraction drops out.
    #[test]
    fn test_subtraction_keeps_its_left_operand() {
        let operand = dynamic_bits("imm4", 4);
        let right = binop(Ty::Bits(4), Binop::Sub, operand.clone(), bits(0, 4));
        assert_eq!(right.expect("no error"), operand);
        let left = binop(Ty::Bits(4), Binop::Sub, bits(0, 4), operand.clone());
        assert!(!left.expect("no error").is_known());
    }

    #[test]
    fn test_inexact_division_errors() {
        let err = binop(Ty::int(), Binop::Div, Value::int(7), Value::int(2))
            .expect_err("does not divide");
        assert!(format!("{err:#}").contains("does not divide"), "{err:#}");
    }

    #[test]
    fn test_operand_settles_result() {
        let flag = Value::Symbolic(Expr::var("cond", Ty::Bool));
        assert_eq!(
            evaluate(Binop::Band, Value::Bool(false), flag.clone()),
            Value::Bool(false)
        );
        assert_eq!(
            evaluate(Binop::Bor, flag, Value::Bool(true)),
            Value::Bool(true)
        );
        let number = Value::Symbolic(Expr::var("n", Ty::int()));
        assert_eq!(
            binop(Ty::int(), Binop::Mul, Value::int(0), number).expect("no error"),
            Value::int(0)
        );
    }

    #[test]
    fn test_operand_drops_out() {
        let flag = Value::Symbolic(Expr::var("cond", Ty::Bool));
        assert_eq!(evaluate(Binop::Band, Value::Bool(true), flag.clone()), flag);
        let number = Value::Symbolic(Expr::var("n", Ty::int()));
        let sum = binop(Ty::int(), Binop::Add, number.clone(), Value::int(0));
        assert_eq!(sum.expect("no error"), number);
    }

    /// A mask that cares about every bit leaves the value it is applied to,
    /// segments and all, so the comparison after it still decides.
    #[test]
    fn test_full_mask_keeps_segments() {
        let masked = binop(Ty::Bits(4), Binop::And, part_known(), bits(0b1111, 4));
        let masked = masked.expect("no error");
        assert_eq!(masked, part_known());
        assert_eq!(
            evaluate(Binop::Eq, masked, bits(0b0100, 4)),
            Value::Bool(false)
        );
    }

    #[test]
    fn test_zero_extend_open_value() {
        let extended = primitive(
            Primitive::ZeroExtend,
            &[BigInt::from(64), BigInt::from(12)],
            &[dynamic_bits("imm12", 12)],
        );
        let bits = extended.expect("no error").expect("a value");
        let bits = bits.as_bits().expect("a bitvector");
        assert_eq!(bits.width(), 64);
        assert_eq!(bits.segments().len(), 2);
    }

    /// A sign extension copies the top bit, so that one bit is what it needs.
    #[test]
    fn test_sign_extend_needs_top_bit() {
        let params = [BigInt::from(8), BigInt::from(4)];
        let unknown = primitive(Primitive::SignExtend, &params, &[dynamic_bits("imm4", 4)]);
        assert_eq!(unknown.expect("no error"), None);
        let known = primitive(Primitive::SignExtend, &params, &[part_known()]);
        let known = known.expect("no error").expect("a value");
        let known = known.as_bits().expect("a bitvector");
        assert_eq!(known.width(), 8);
        // The top bit is one, so the four bits of padding join the two known
        // bits below them into a single literal segment.
        assert_eq!(known.known_bit(7), Some(true));
        assert_eq!(known.segments().len(), 2);
    }

    #[test]
    fn test_shift_slices_segments() {
        let shifted = primitive(
            Primitive::Lsl,
            &[BigInt::from(4)],
            &[part_known(), Value::int(2)],
        );
        let shifted = shifted.expect("no error").expect("a value");
        let shifted = shifted.as_bits().expect("a bitvector");
        assert_eq!(shifted.width(), 4);
        // The two unknown bits move up, and the two zeros shifted in are known.
        assert_eq!(shifted.known_bit(0), Some(false));
        assert_eq!(shifted.known_bit(2), None);
    }

    #[test]
    fn test_open_argument_declines() {
        let unknown = primitive(
            Primitive::UInt,
            &[BigInt::from(4)],
            &[dynamic_bits("Rd", 4)],
        );
        assert_eq!(unknown.expect("no error"), None);
    }
    /// What does not evaluate is the operation itself.
    #[test]
    fn test_residual_carries_the_operation() {
        let left = Value::Symbolic(Expr::var("a", Ty::int()));
        let right = Value::Symbolic(Expr::var("b", Ty::int()));
        let sum = binop(Ty::int(), Binop::Add, left, right).expect("no error");
        assert!(!sum.is_known(), "{sum:?}");
        assert_eq!(sum.ty(), Ty::int());
    }
}
