//! Lowering an encoding's semantics to a Verus specification.

// Apply strict enum matching, so every semantics node must be emitted.
#![deny(clippy::wildcard_enum_match_arm)]

pub mod library;

use std::fmt;

use anyhow::Context as _;
use num_bigint::BigInt;
use strum::IntoStaticStr;

use crate::ir;
use crate::verus::{BinOp, Expr, Path, UnOp};
use library::{Element, Integer, Library, NATIVE_WIDTH, Target};

/// The variable name the machine state is threaded under.
const STATE_NAME: &str = "state";

/// A construct the emitter does not support.
#[derive(Debug, Clone, PartialEq, Eq, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Unsupported {
    /// A subprogram the library does not define.
    Callee(ir::Name),
    /// A state element the machine does not hold.
    State(ir::Name),
    /// A bitwise operation above the native width.
    Width(u32),
    /// An operator the library does not define.
    Operator(ir::Binop),
    /// A field of a record.
    RecordField(ir::Name),
    /// A string, which only ever names a diagnostic or a machine's choice.
    Str,
}

impl Unsupported {
    /// A short stable name, distinct for each construct.
    pub fn label(&self) -> &'static str {
        self.into()
    }
}

impl fmt::Display for Unsupported {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())?;
        match self {
            Unsupported::Callee(name)
            | Unsupported::State(name)
            | Unsupported::RecordField(name) => write!(f, ": {name}"),
            Unsupported::Width(width) => write!(f, ": {width}"),
            Unsupported::Operator(op) => write!(f, ": {op}"),
            Unsupported::Str => Ok(()),
        }
    }
}

/// Why an encoding did not emit.
#[derive(Debug)]
pub enum Error {
    /// A construct the emitter does not support.
    ///
    /// Expected, since the emitter's rules do not cover every construct.
    Unsupported(Unsupported),
    /// A failure emitting the semantics.
    ///
    /// Unexpected, and indicates a bug in the emitter or a defect in the
    /// semantics it was given.
    Failed(anyhow::Error),
}

impl From<anyhow::Error> for Error {
    fn from(err: anyhow::Error) -> Error {
        Error::Failed(err)
    }
}

type Result<T> = std::result::Result<T, Error>;

/// Stop on a construct the emitter has no rule for.
macro_rules! unsupported {
    ($construct:expr) => {
        return ::std::result::Result::Err(Error::Unsupported($construct))
    };
}

/// Stop on a defect in what reached the emitter, showing the reason.
macro_rules! fail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err(Error::Failed(::anyhow::anyhow!($($arg)*)))
    };
}

/// Lowers an encoding's semantics to a Verus specification.
#[derive(Debug)]
pub struct Emitter<'a> {
    library: &'a Library,
}

impl<'a> Emitter<'a> {
    pub fn new(library: &'a Library) -> Emitter<'a> {
        Emitter { library }
    }

    /// Emit one expression of the semantics.
    pub fn expr(&self, expr: &ir::Expr) -> Result<Expr> {
        match &expr.kind {
            ir::ExprKind::Int(value) => Ok(Expr::int(value.clone())),
            ir::ExprKind::Bool(value) => Ok(Expr::bool(*value)),
            ir::ExprKind::Bits(value) => {
                let width = expr
                    .ty
                    .width()
                    .context("a bitvector literal needs a width")?;
                let value = Expr::int(BigInt::from(value.clone()));
                Ok(Expr::call(library::bits_new(width), vec![value]))
            }
            ir::ExprKind::Label(name) => match expr.ty.named() {
                Some(enumeration) => Ok(Expr::Path(library::label_path(enumeration, name))),
                None => fail!("the label {name} is at {}, which is not named", expr.ty),
            },
            ir::ExprKind::Var(name) => Ok(Expr::path(name)),
            ir::ExprKind::Unop(node) => self.unop(node),
            ir::ExprKind::Binop(node) => self.binop(node, &expr.ty),
            ir::ExprKind::Atc(value) => self.atc(value, &expr.ty),
            ir::ExprKind::Call(call) => self.call(call, &expr.ty),
            ir::ExprKind::Slice(slice) => self.slice(slice, &expr.ty),
            ir::ExprKind::Concat(parts) => self.concat(parts),
            ir::ExprKind::Read(read) => self.read(read),
            ir::ExprKind::Arbitrary => Ok(Expr::Arbitrary),
            ir::ExprKind::GetField(field) => {
                unsupported!(Unsupported::RecordField(field.field.clone()))
            }
            ir::ExprKind::Str(_) => unsupported!(Unsupported::Str),
        }
    }

    /// One expression, emitted at the integer type its position takes.
    fn integer_expr(&self, expr: &ir::Expr, ty: Integer) -> Result<Expr> {
        let value = self.expr(expr)?;
        let actual =
            Integer::of(&expr.ty).context("the value at an integer position is not an integer")?;
        // A literal takes the type of its position rather than carrying one.
        if matches!(expr.kind, ir::ExprKind::Int(_)) {
            return Ok(value);
        }
        Ok(coerced(value, actual, ty))
    }

    fn unop(&self, node: &ir::Unary) -> Result<Expr> {
        let operand = self.expr(&node.operand)?;
        Ok(match node.op {
            ir::Unop::Bnot => Expr::unary(UnOp::Not, operand),
            ir::Unop::Neg => Expr::unary(UnOp::Neg, operand),
            // Rust's `!` is boolean here, so bitwise inversion is a method.
            ir::Unop::Not => Expr::method(operand, "not", [], Vec::new()),
        })
    }

    fn binop(&self, node: &ir::Binary, ty: &ir::Ty) -> Result<Expr> {
        match node.op {
            ir::Binop::Add => self.additive(node, BinOp::Add, "add"),
            ir::Binop::Sub => self.additive(node, BinOp::Sub, "sub"),
            ir::Binop::Mul => self.binary_operator(node, BinOp::Mul),
            ir::Binop::And => self.bitwise(node, "and"),
            ir::Binop::Or => self.bitwise(node, "or"),
            ir::Binop::Xor => self.bitwise(node, "xor"),
            ir::Binop::Divrm => self.integer_call("divrm", node, Integer::Int, ty),
            ir::Binop::Mod => self.integer_call("modulo", node, Integer::Int, ty),
            ir::Binop::Shl => self.integer_call("shl", node, Integer::Nat, ty),
            ir::Binop::Eq => self.binary_operator(node, BinOp::Eq),
            ir::Binop::Ne => self.binary_operator(node, BinOp::Ne),
            ir::Binop::Lt => self.binary_operator(node, BinOp::Lt),
            ir::Binop::Le => self.binary_operator(node, BinOp::Le),
            ir::Binop::Gt => self.binary_operator(node, BinOp::Gt),
            ir::Binop::Ge => self.binary_operator(node, BinOp::Ge),
            ir::Binop::Band => self.binary_operator(node, BinOp::And),
            ir::Binop::Bor => self.binary_operator(node, BinOp::Or),
            ir::Binop::Impl => self.binary_operator(node, BinOp::Imply),
            ir::Binop::Beq => self.binary_operator(node, BinOp::Equiv),
            ir::Binop::Div | ir::Binop::Shr | ir::Binop::Pow => {
                unsupported!(Unsupported::Operator(node.op))
            }
        }
    }

    /// One of Verus's own operators, which mixes the two integer types freely.
    fn binary_operator(&self, node: &ir::Binary, op: BinOp) -> Result<Expr> {
        let left = self.expr(&node.left)?;
        let right = self.expr(&node.right)?;
        Ok(Expr::binary(op, left, right))
    }

    /// Addition or subtraction, which the two operand types decide between.
    fn additive(&self, node: &ir::Binary, op: BinOp, name: &str) -> Result<Expr> {
        match (&node.left.ty, &node.right.ty) {
            // The library names it over a bitvector, under a second name where
            // the value added is an integer.
            (ir::Ty::Bits(_), ir::Ty::Bits(_)) => {
                let left = self.expr(&node.left)?;
                let right = self.expr(&node.right)?;
                Ok(Expr::method(left, name, [], vec![right]))
            }
            (ir::Ty::Bits(_), _) => {
                let left = self.expr(&node.left)?;
                let right = self.integer_expr(&node.right, Integer::Int)?;
                Ok(Expr::method(left, format!("{name}_int"), [], vec![right]))
            }
            _ => self.binary_operator(node, op),
        }
    }

    /// A bitwise operation, which the library defines by casting to a machine
    /// word and so cannot carry above that width.
    fn bitwise(&self, node: &ir::Binary, name: &str) -> Result<Expr> {
        let width = node
            .left
            .ty
            .width()
            .context("a bitwise operation needs a width")?;
        if width > NATIVE_WIDTH {
            unsupported!(Unsupported::Width(width));
        }
        let left = self.expr(&node.left)?;
        let right = self.expr(&node.right)?;
        Ok(Expr::method(left, name, [], vec![right]))
    }

    /// One of ASL's integer operators that the library defines, taking and
    /// returning an `int`.
    fn integer_call(
        &self,
        name: &str,
        node: &ir::Binary,
        right: Integer,
        ty: &ir::Ty,
    ) -> Result<Expr> {
        let args = vec![
            self.integer_expr(&node.left, Integer::Int)?,
            self.integer_expr(&node.right, right)?,
        ];
        let call = Expr::call(Path::plain(name), args);
        let result =
            Integer::of(ty).context("the result of an integer operation is not an integer")?;
        Ok(coerced(call, Integer::Int, result))
    }

    /// An asserted type conversion, as the claim its type states.
    fn atc(&self, value: &ir::Expr, ty: &ir::Ty) -> Result<Expr> {
        let rendered = self.expr(value)?;
        match ty {
            ir::Ty::Int(ir::ConstraintKind::WellConstrained(constraints)) => {
                match int_constraints_hold(&rendered, constraints) {
                    Some(holds) => Ok(Expr::asserted(holds, rendered)),
                    None => Ok(rendered),
                }
            }
            ir::Ty::Int(ir::ConstraintKind::UnConstrained)
            | ir::Ty::Bits(_)
            | ir::Ty::Bool
            | ir::Ty::Str
            | ir::Ty::Tuple(_)
            | ir::Ty::Named(_) => Ok(rendered),
        }
    }

    fn call(&self, call: &ir::Call, ty: &ir::Ty) -> Result<Expr> {
        let name = call.callee.name();
        let args: Vec<ir::Ty> = call.args.iter().map(|arg| arg.ty.clone()).collect();
        let Some(target) = library::target(name, &args, ty) else {
            unsupported!(Unsupported::Callee(name.clone()));
        };
        let widths = library::width_const_generic_args(&call.params, &args, &target);
        Ok(match target {
            Target::Machine(method) => {
                let receiver = Expr::path(STATE_NAME);
                Expr::method(receiver, method, widths, self.exprs(&call.args)?)
            }
            Target::Method(method) => {
                // `target` names a method only where the first argument is a
                // bitvector, so there is one here to receive it.
                let Some((receiver, rest)) = call.args.split_first() else {
                    fail!("the library names {name} a method, which takes no receiver");
                };
                Expr::method(self.expr(receiver)?, method, widths, self.exprs(rest)?)
            }
            Target::Associated { class, name } => {
                let path = class.push(crate::verus::PathSegment::generic(name, widths));
                Expr::call(path, self.exprs(&call.args)?)
            }
            Target::Free(name) => Expr::call(Path::generic(name, widths), self.exprs(&call.args)?),
        })
    }

    /// A run of bits, taken from a bitvector or from the bitvector an integer
    /// makes.
    fn slice(&self, slice: &ir::Slice, ty: &ir::Ty) -> Result<Expr> {
        let offset = u64::from(slice.range.offset);
        let taken = u64::from(slice.range.width);
        match &slice.value.ty {
            ir::Ty::Bits(_) => {
                let value = self.expr(&slice.value)?;
                Ok(Expr::method(value, "slice", [offset, taken], Vec::new()))
            }
            ir::Ty::Int(_) => {
                let value = self.integer_expr(&slice.value, Integer::Int)?;
                let width = ty.width().context("a slice of an integer needs a width")?;
                Ok(Expr::call(
                    library::bits_int_slice(width, offset),
                    vec![value],
                ))
            }
            ir::Ty::Bool | ir::Ty::Str | ir::Ty::Tuple(_) | ir::Ty::Named(_) => fail!(
                "a slice takes a bitvector or an integer, not {}",
                slice.value.ty
            ),
        }
    }

    /// Bitvectors concatenated into one value.
    fn concat(&self, parts: &[ir::Expr]) -> Result<Expr> {
        let mut segments = Vec::new();
        for part in parts {
            let width = part
                .ty
                .width()
                .context("a concatenation takes bitvectors")?;
            segments.push(Segment {
                value: self.expr(part)?,
                width,
            });
        }
        concatenated(segments)
    }

    /// A read of machine state, joining the elements its field list names.
    fn read(&self, read: &ir::Read) -> Result<Expr> {
        // An empty field list reads the whole global; otherwise one element
        // per field, concatenated most significant first.
        let named: Vec<Option<&str>> = match read.fields.as_slice() {
            [] => vec![None],
            fields => fields.iter().map(|field| Some(field.as_str())).collect(),
        };
        let mut segments = Vec::new();
        for field in named {
            let Some(held) = self.library.element(&read.state, field) else {
                let access = match field {
                    Some(field) => format!("{}.[{field}]", read.state),
                    None => read.state.clone(),
                };
                unsupported!(Unsupported::State(access));
            };
            segments.push(Segment {
                value: projection(held),
                width: held.width,
            });
        }
        concatenated(segments)
    }

    /// Every expression of a list.
    fn exprs(&self, exprs: &[ir::Expr]) -> Result<Vec<Expr>> {
        exprs.iter().map(|expr| self.expr(expr)).collect()
    }
}

/// One bitvector of a concatenation.
struct Segment {
    value: Expr,
    width: u32,
}

/// Bitvectors concatenated into one value, most significant first.
fn concatenated(segments: Vec<Segment>) -> Result<Expr> {
    // Each segment goes above what the ones after it are concatenated into, so
    // calls nest to the right and every `hi` argument is a segment itself.
    let mut segments = segments.into_iter().rev();
    let Some(mut low) = segments.next() else {
        fail!("a concatenation has no parts");
    };
    for high in segments {
        let path = library::bits_concat(high.width, low.width);
        let width = high.width + low.width;
        low = Segment {
            value: Expr::call(path, vec![high.value, low.value]),
            width,
        };
    }
    Ok(low.value)
}

/// Where one storage element is reached on the machine: `state.pstate.n`.
fn projection(element: &Element) -> Expr {
    element
        .path()
        .iter()
        .fold(Expr::path(STATE_NAME), Expr::field)
}

/// A value cast where it carries one integer type and its position takes the
/// other.
fn coerced(value: Expr, have: Integer, want: Integer) -> Expr {
    if have == want {
        return value;
    }
    Expr::cast(value, want.ty())
}

/// The claim a constrained integer type makes about a value.
fn int_constraints_hold(value: &Expr, constraints: &[ir::IntConstraint]) -> Option<Expr> {
    constraints
        .iter()
        .map(|constraint| int_constraint_holds(value, constraint))
        .reduce(Expr::or)
}

/// The claim one constraint of a type makes.
fn int_constraint_holds(value: &Expr, constraint: &ir::IntConstraint) -> Expr {
    match constraint {
        ir::IntConstraint::Exact(bound) => compared(value, BinOp::Eq, bound),
        ir::IntConstraint::Range(interval) => Expr::and(
            compared(value, BinOp::Ge, &interval.low),
            compared(value, BinOp::Le, &interval.high),
        ),
    }
}

/// A value compared against one bound of its type.
fn compared(value: &Expr, op: BinOp, bound: &BigInt) -> Expr {
    Expr::binary(op, value.clone(), Expr::int(bound.clone()))
}
