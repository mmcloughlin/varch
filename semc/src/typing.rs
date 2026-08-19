//! The type domain of the semantics.

// Apply strict enum matching to help ensure full case coverage.
#![deny(clippy::wildcard_enum_match_arm)]

use anyhow::{Context as _, Result, bail};

use crate::ir::{Binop, ConstraintKind, Ty, Unop};

/// The operators ASL applies to two integers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IntOp {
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
pub(crate) enum BoolOp {
    Band,
    Bor,
    Impl,
    Beq,
}

/// The operators ASL applies to two bitvectors of one width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BitsOp {
    Add,
    Sub,
    And,
    Or,
    Xor,
}

/// Equality, which ASL writes over every type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Equality {
    Eq,
    Ne,
}

/// What an operator resolves to once its operand types are known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operation {
    Int(IntOp),
    Bool(BoolOp),
    Bits(BitsOp),
    /// A bitvector and an integer, which ASL allows for addition and
    /// subtraction and takes modulo the bitvector's width.
    BitsInt(BitsOp),
    Equality(Equality),
}

impl Operation {
    fn accepts(self, left: &Ty, right: &Ty) -> bool {
        match (self, left, right) {
            (Operation::Int(_), Ty::Int(_), Ty::Int(_))
            | (Operation::Bool(_), Ty::Bool, Ty::Bool)
            | (Operation::BitsInt(_), Ty::Bits(_), Ty::Int(_)) => true,
            (Operation::Bits(_), Ty::Bits(left), Ty::Bits(right)) => left == right,
            (Operation::Equality(_), ..) => left.same_kind(right),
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

    /// The operand types ASL allows for an operator.
    ///
    /// ASL spells the bitwise operators and the boolean connectives
    /// differently, so `And` over bitvectors and `Band` over booleans are
    /// separate operators rather than one operator over two types.
    fn of(op: Binop) -> Signature {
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
}

/// Returns the operation an operator resolves to for two operand types.
///
/// The export is type checked, so operand types ASL does not allow are an
/// error rather than a case this does not cover.
pub(crate) fn operation(op: Binop, left: &Ty, right: &Ty) -> Result<Operation> {
    resolve(op, left, right)
        .with_context(|| format!("the operator {op:?} applied to {left} and {right}"))
}

fn resolve(op: Binop, left: &Ty, right: &Ty) -> Option<Operation> {
    match Signature::of(op) {
        Signature::Mono(operation) => operation.accepts(left, right).then_some(operation),
        Signature::Additive { int, bits } => match (left, right) {
            (Ty::Int(_), Ty::Int(_)) => Some(Operation::Int(int)),
            (Ty::Bits(left), Ty::Bits(right)) if left == right => Some(Operation::Bits(bits)),
            // ASL puts the integer on the right only.
            (Ty::Bits(_), Ty::Int(_)) => Some(Operation::BitsInt(bits)),
            _ => None,
        },
    }
}

/// Returns the type a binary operation produces.
///
/// An integer result is unconstrained, since the constraint the reference
/// would have inferred does not follow from the operand types. It infers
/// `integer{0..14}` for the sum of two `integer{0..7}`, where this gives a
/// plain `integer`.
pub(crate) fn binop(op: Binop, left: &Ty, right: &Ty) -> Result<Ty> {
    Ok(match operation(op, left, right)? {
        Operation::Int(op) => match op {
            IntOp::Add
            | IntOp::Sub
            | IntOp::Mul
            | IntOp::Div
            | IntOp::Divrm
            | IntOp::Mod
            | IntOp::Shl
            | IntOp::Shr
            | IntOp::Pow => Ty::int(),
            IntOp::Lt | IntOp::Le | IntOp::Gt | IntOp::Ge => Ty::Bool,
        },
        Operation::Bool(_) | Operation::Equality(_) => Ty::Bool,
        // Two bitvectors of one width, or a bitvector with an integer on its
        // right, so the left operand carries the width either way.
        Operation::Bits(_) | Operation::BitsInt(_) => left.clone(),
    })
}

/// Returns the type covering two others.
///
/// Two constrained integers join as the union of what each allows, which is
/// the constraint ASL writes for the pair. Anything else has to agree already,
/// since the semantics carry no type wide enough to hold both.
pub(crate) fn join(left: &Ty, right: &Ty) -> Result<Ty> {
    Ok(match (left, right) {
        _ if left == right => left.clone(),
        (Ty::Int(left), Ty::Int(right)) => Ty::Int(union(left, right)),
        _ => bail!("no type covers both {left} and {right}"),
    })
}

/// Reports whether every value of the narrower type is a value of the wider.
///
/// A constrained integer covers another where each of the narrower's
/// constraints sits inside one of the wider's. One spanning two of them is
/// not recognised, and no type the architecture writes needs it.
pub(crate) fn covers(wider: &Ty, narrower: &Ty) -> bool {
    match (wider, narrower) {
        _ if wider == narrower => true,
        (Ty::Int(ConstraintKind::UnConstrained), Ty::Int(_)) => true,
        (
            Ty::Int(ConstraintKind::WellConstrained(wider)),
            Ty::Int(ConstraintKind::WellConstrained(narrower)),
        ) => narrower
            .iter()
            .all(|inner| wider.iter().any(|outer| outer.covers(inner))),
        _ => false,
    }
}

/// The constraint allowing every value that either of two allows.
///
/// A plain `integer` allows all of them, so a union with one is unconstrained.
fn union(left: &ConstraintKind, right: &ConstraintKind) -> ConstraintKind {
    let (ConstraintKind::WellConstrained(left), ConstraintKind::WellConstrained(right)) =
        (left, right)
    else {
        return ConstraintKind::UnConstrained;
    };
    let mut allowed = left.clone();
    for constraint in right {
        if !allowed.contains(constraint) {
            allowed.push(constraint.clone());
        }
    }
    ConstraintKind::WellConstrained(allowed)
}

/// Returns the type a unary operation produces.
pub(crate) fn unop(op: Unop, operand: &Ty) -> Result<Ty> {
    Ok(match (op, operand) {
        (Unop::Bnot, Ty::Bool) => Ty::Bool,
        (Unop::Neg, Ty::Int(_)) => Ty::int(),
        (Unop::Not, Ty::Bits(_)) => operand.clone(),
        (op, ty) => bail!("the operator {op:?} applied to {ty}"),
    })
}

#[cfg(test)]
mod tests {
    use crate::ir::{Binop, ConstraintKind, IntConstraint, Ty, Unop};

    use super::{binop, covers, unop};

    #[test]
    fn test_comparison_over_integers() {
        assert_eq!(
            binop(Binop::Sub, &Ty::int(), &Ty::int()).unwrap(),
            Ty::int()
        );
        assert_eq!(binop(Binop::Lt, &Ty::int(), &Ty::int()).unwrap(), Ty::Bool);
    }

    /// A bitvector result takes its width from the operands.
    #[test]
    fn test_bitvector_width() {
        let bits = Ty::Bits(8);
        assert_eq!(binop(Binop::And, &bits, &bits).unwrap(), bits);
        assert_eq!(binop(Binop::Add, &bits, &Ty::int()).unwrap(), bits);
        assert_eq!(unop(Unop::Not, &bits).unwrap(), bits);
    }

    #[test]
    fn test_rejects_disallowed_operands() {
        assert!(binop(Binop::And, &Ty::int(), &Ty::int()).is_err());
        assert!(binop(Binop::Add, &Ty::Bits(8), &Ty::Bits(16)).is_err());
        assert!(unop(Unop::Not, &Ty::Bool).is_err());
    }

    #[test]
    fn test_covers_integer_ranges() {
        let narrow = Ty::Int(ConstraintKind::range(0, 4));
        let wide = Ty::Int(ConstraintKind::range(0, 7));
        assert!(covers(&narrow, &Ty::Int(ConstraintKind::exact(3))));
        assert!(!covers(&narrow, &Ty::Int(ConstraintKind::exact(7))));
        assert!(covers(&wide, &narrow));
        assert!(!covers(&narrow, &wide));
        assert!(covers(&Ty::int(), &narrow));
        assert!(!covers(&narrow, &Ty::int()));
    }

    /// An operand size is `integer{32,64}`, so a constraint is a list.
    #[test]
    fn test_covers_listed_integers() {
        let sizes = Ty::Int(ConstraintKind::WellConstrained(vec![
            IntConstraint::Exact(32.into()),
            IntConstraint::Exact(64.into()),
        ]));
        assert!(covers(&sizes, &Ty::Int(ConstraintKind::exact(64))));
        assert!(!covers(&sizes, &Ty::Int(ConstraintKind::exact(48))));
    }

    #[test]
    fn test_rejects_covering_other_kinds() {
        assert!(covers(&Ty::Bits(32), &Ty::Bits(32)));
        assert!(!covers(&Ty::Bits(64), &Ty::Bits(32)));
        assert!(!covers(&Ty::int(), &Ty::Bits(32)));
    }
}
