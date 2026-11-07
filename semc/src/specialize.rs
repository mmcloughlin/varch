//! Specializing an encoding's pseudocode against the bits the encoding fixes.
//!
//! Walks the function an encoding binds to, computing everything those bits
//! determine and emitting semantics for the rest.

// Apply strict enum matching, so that a construct the pseudocode can carry is
// handled or reported rather than falling into a wildcard.
#![deny(clippy::wildcard_enum_match_arm)]

mod builder;
mod globals;
mod locals;

use std::collections::BTreeSet;

use anyhow::{Context as _, anyhow, bail, ensure};
use itertools::Itertools as _;
use num_bigint::{BigInt, BigUint};

use asl::ast::{self, GlobalDeclKeyword, SubprogramType};
use asl::profile::TargetState;
use asl::program::{Program, Resolution};

use crate::bind::Binding;
use crate::boundary::{Policy, PolicyTable, Primitive, Split};
use crate::eval;
use crate::ir::{
    Access, Assign, Binder, Binop, Bit, BitRange, Block, Call, ConstraintKind, Effect, Expr,
    ExprKind, Field, FuncName, GetField, If, IntConstraint, Interval, LetTuple, Name, Semantics,
    Slice, Stmt, Ty, Unop, Write,
};
use crate::print::Fields;
use crate::support::{Construct, Unsupported};
use crate::typing;
use crate::value::{BitValue, Fill, Label, Value};

use builder::Builder;
use globals::FixedGlobals;
use locals::{Frame, Locals};

// Counted loops in the MRA architecture are short, so unrolling a long one
// likely indicates a problem.
const UNROLL_LIMIT: u32 = 256;

// How deep calls may nest, which bounds both recursion in the pseudocode and
// the native stack the traversal uses.
const INLINE_DEPTH_LIMIT: usize = 64;

// How many values one argument of a split may take. The body is specialized
// once per value, so many values likely indicate a mistake in the policy table.
const SPLIT_LIMIT: usize = 32;

/// The outcome of specializing one encoding.
#[derive(Debug)]
pub enum Outcome {
    Semantics(Semantics),
    Unsupported(Unsupported),
}

impl Outcome {
    /// The semantics specialization built, if any.
    pub fn as_semantics(&self) -> Option<&Semantics> {
        match self {
            Outcome::Semantics(semantics) => Some(semantics),
            Outcome::Unsupported(_) => None,
        }
    }

    /// The unsupported construct, if any.
    pub fn as_unsupported(&self) -> Option<&Unsupported> {
        match self {
            Outcome::Semantics(_) => None,
            Outcome::Unsupported(unsupported) => Some(unsupported),
        }
    }
}

/// Specialization against one exported program.
#[derive(Debug)]
pub struct Specializer<'a> {
    program: &'a Program,
    policies: PolicyTable,
    fixed_globals: FixedGlobals,
}

impl<'a> Specializer<'a> {
    /// Construct a specializer for one program, targeting one machine state.
    pub fn new(program: &'a Program, target: &TargetState) -> anyhow::Result<Specializer<'a>> {
        Ok(Specializer {
            program,
            policies: PolicyTable::checked(program)?,
            fixed_globals: FixedGlobals::new(program, target)?,
        })
    }

    /// Specializes the function an encoding binds to.
    ///
    /// Reaching an unsupported construct is not an error; the outcome reports
    /// it. Any other failure is returned as an error.
    pub fn specialize(&self, binding: &Binding) -> anyhow::Result<Outcome> {
        self.build(binding)
            .with_context(|| format!("specializing {}", binding.encoding))
    }

    fn build(&self, binding: &Binding) -> anyhow::Result<Outcome> {
        // Confirm binding and function argument names agree.
        let func = self
            .program
            .func(&binding.function)
            .ok_or_else(|| anyhow!("the export declares no function {}", binding.function))?;
        for (declared, bound) in func.args.iter().zip(&binding.args) {
            if declared.name != bound.name {
                bail!(
                    "{} takes {} where the binding supplies {}",
                    binding.function,
                    declared.name,
                    bound.name
                );
            }
        }

        // Specialize the call against the bits the encoding fixes.
        let params = binding.params();
        let mut specialization = Specialization::new(self, &params);
        let ended = specialization.procedure(Invocation::from_binding(binding));

        // Collect what that emitted into the encoding's semantics.
        let body = match ended {
            Ok(()) => Block::plain(specialization.builder.finish()),
            Err(Stop::Halted) => Block::halting(specialization.builder.finish()),
            Err(Stop::Unsupported(unsupported)) => return Ok(Outcome::Unsupported(unsupported)),
            Err(Stop::Failed(err)) => return Err(err),
        };
        Ok(Outcome::Semantics(Semantics {
            encoding: binding.encoding.clone(),
            function: binding.function.clone(),
            params,
            body,
        }))
    }
}

/// Why the traversal stopped.
///
/// Halting is not a failure: the path was specialized successfully.
#[derive(Debug)]
enum Stop {
    Unsupported(Unsupported),
    Failed(anyhow::Error),
    /// A path ended by a `noreturn` call or undefined encoding.
    Halted,
}

impl Stop {
    /// Annotate the stop with the subprogram stack it occurred in.
    fn located_in(self, stack: &[Name]) -> Stop {
        match self {
            // The frame a stop passes first holds the whole stack; one further
            // out has already left the subprogram that stopped.
            Stop::Unsupported(unsupported) if unsupported.stack.is_empty() => {
                Stop::Unsupported(unsupported.located_in(stack))
            }
            located @ (Stop::Unsupported(_) | Stop::Failed(_) | Stop::Halted) => located,
        }
    }
}

impl From<anyhow::Error> for Stop {
    fn from(err: anyhow::Error) -> Stop {
        Stop::Failed(err)
    }
}

type Result<T> = std::result::Result<T, Stop>;

/// Stop on a construct specialization does not support.
macro_rules! unsupported {
    ($construct:expr, $($arg:tt)*) => {
        return ::std::result::Result::Err(Stop::Unsupported(Unsupported::new(
            $construct,
            format!($($arg)*),
        )))
    };
}

/// Stop on a specialization failure, showing the reason.
macro_rules! fail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err(Stop::Failed(::anyhow::anyhow!($($arg)*)))
    };
}

/// Where control goes after a statement.
#[derive(Debug)]
enum Flow {
    /// On to the next statement.
    Next,
    /// Out of the subprogram, with the value it returns.
    Return(Option<Value>),
}

/// One branch of a conditional, as specialized.
#[derive(Debug)]
struct Arm {
    stmts: Vec<Stmt>,
    exit: ArmExit,
}

/// Where control went at the end of an arm, and what the arm left behind.
///
/// This is [`Flow`] seen from the conditional: the halt that normally travels
/// as a stop is a third case here, and an arm that carries on leaves the
/// locals it wrote.
#[derive(Debug)]
enum ArmExit {
    /// Control carries on past the conditional, with the locals the arm left.
    FallThrough(Frame),
    /// Control left the subprogram, with the value it hands back.
    ///
    /// No frame comes with it. ASL propagates a return out of every enclosing
    /// statement, so nothing of the subprogram runs afterwards and no local of
    /// it is read again.
    Return(Option<Value>),
    /// Control ended, as a `noreturn` call or a case that cannot arise ends
    /// it.
    Halt,
}

impl ArmExit {
    /// The locals the arm left, where control carries on past it.
    fn frame(&self) -> Option<&Frame> {
        match self {
            ArmExit::FallThrough(frame) => Some(frame),
            ArmExit::Return(_) | ArmExit::Halt => None,
        }
    }

    /// The value the arm returned, where it returned one.
    fn returned(&self) -> Option<&Value> {
        match self {
            ArmExit::Return(value) => value.as_ref(),
            ArmExit::FallThrough(_) | ArmExit::Halt => None,
        }
    }

    /// The block an arm leaving this way becomes, yielding the values the
    /// conditional binds.
    fn block(&self, stmts: Vec<Stmt>, values: Vec<Expr>) -> Block {
        match self {
            ArmExit::Halt => Block::halting(stmts),
            ArmExit::FallThrough(_) | ArmExit::Return(_) => Block::yielding(stmts, values),
        }
    }

    /// Reports whether one arm returns where the other carries on.
    ///
    /// It is the one pair a conditional cannot join, since the value one hands
    /// back has no counterpart on the path the other takes.
    fn disagrees_about_returning(&self, other: &ArmExit) -> bool {
        matches!(
            (self, other),
            (ArmExit::Return(_), ArmExit::FallThrough(_))
                | (ArmExit::FallThrough(_), ArmExit::Return(_))
        )
    }
}

/// One name a conditional binds, and what each arm yields for it.
#[derive(Debug)]
struct Join {
    field: Field,
    /// What the `then` arm yields, and nothing where it does not fall
    /// through.
    then: Option<Expr>,
    /// What the `otherwise` arm yields, on the same terms.
    otherwise: Option<Expr>,
    source: Source,
}

/// What a bound name stands for once the conditional has been emitted.
#[derive(Debug)]
enum Source {
    /// A local of the subprogram, which reads the bound name from here on.
    Local(Name),
    /// The value the subprogram hands back.
    Returned,
    /// One element of a tuple the subprogram hands back, in order.
    Element,
}

/// The storage a name in the pseudocode refers to, and what it holds.
#[derive(Debug)]
enum Storage<'a> {
    Local(&'a Value),
    /// A global constant, with the value the export carries for it.
    Constant(&'a ast::Literal),
    /// A global the export gives no value, which reads as machine state.
    Global,
}

impl Storage<'_> {
    /// Reports whether the name is local to the subprogram.
    fn is_local(&self) -> bool {
        match self {
            Storage::Local(_) => true,
            Storage::Constant(_) | Storage::Global => false,
        }
    }
}

/// Range of bits referenced by a slice operation.
///
/// The encoding must decide the width of any slice operation, so the width is
/// always known here. The offset may still be symbolic.
#[derive(Debug)]
struct SliceBounds {
    offset: Offset,
    width: u32,
}

/// The bit position of a slice operation.
#[derive(Debug)]
enum Offset {
    /// A position fixed by the encoding.
    Fixed(u32),
    /// A symbolic position known only at runtime.
    Symbolic(Expr),
}

impl Offset {
    fn from_value(value: Value) -> Result<Offset> {
        if let Some(number) = value.as_int() {
            let offset =
                u32::try_from(number).with_context(|| format!("a slice at bit {number}"))?;
            return Ok(Offset::Fixed(offset));
        }

        // ASL indices are integers. Reaching any other type during
        // specialization is an error.
        if !matches!(value.ty(), Ty::Int(_)) {
            fail!("a slice at {}", describe(&value));
        }
        Ok(Offset::Symbolic(value.into_expr()?))
    }
}

/// A call whose width parameters and arguments have been evaluated.
struct Invocation {
    name: Name,
    params: Vec<BigInt>,
    args: Vec<Value>,
}

impl Invocation {
    /// The call an encoding makes, taking the bits it fixes as the arguments.
    ///
    /// A generated instruction function has no width parameters, since the
    /// encoding decides every width inside it.
    fn from_binding(binding: &Binding) -> Invocation {
        Invocation {
            name: binding.function.clone(),
            params: Vec::new(),
            args: binding
                .args
                .iter()
                .map(|bound| Value::Bits(bound.value.clone()))
                .collect(),
        }
    }
}

/// One encoding's specialization.
struct Specialization<'p> {
    specializer: &'p Specializer<'p>,
    builder: Builder,
    locals: Locals,
    /// The subprograms being specialized, outermost first.
    stack: Vec<Name>,
}

impl<'p> Specialization<'p> {
    fn new(specializer: &'p Specializer<'p>, params: &[Field]) -> Specialization<'p> {
        Specialization {
            specializer,
            builder: Builder::new(params.iter().map(|field| field.name.clone())),
            locals: Locals::new(),
            stack: Vec::new(),
        }
    }

    /// Specializes a call by traversing the callee's body in place.
    ///
    /// The names inside the callee are its own, and the statements it emits
    /// land in the caller's block.
    fn inline(&mut self, invocation: Invocation) -> Result<Flow> {
        let func = self.declaration(&invocation)?;
        self.frame(&func.name, |this| {
            this.bind_arguments(func, invocation);
            this.subprogram(&func.body)
        })
    }

    /// Specializes a call by splitting on some of its arguments.
    ///
    /// Dispatches on each argument in turn, each nested in the one before. If
    /// the arguments are known, this behaves like inlining.
    fn split(&mut self, invocation: Invocation, split: Split) -> Result<Flow> {
        let func = self.declaration(&invocation)?;
        self.frame(&func.name, |this| {
            this.bind_arguments(func, invocation);
            this.dispatch(func, split.arguments)
        })
    }

    /// The subprogram a call reaches, checked against the call's parameters and
    /// arguments.
    fn declaration(&self, invocation: &Invocation) -> Result<&'p ast::Func> {
        let program = self.specializer.program;
        let Some(func) = program.func(&invocation.name) else {
            fail!("the export declares no function {}", invocation.name);
        };
        if func.parameters.len() != invocation.params.len() {
            fail!(
                "{} takes {} parameters and the call supplies {}",
                invocation.name,
                func.parameters.len(),
                invocation.params.len()
            );
        }
        if func.args.len() != invocation.args.len() {
            fail!(
                "{} takes {} arguments and the call supplies {}",
                invocation.name,
                func.args.len(),
                invocation.args.len()
            );
        }
        Ok(func)
    }

    /// Binds what a call supplies to the names its callee declares.
    ///
    /// Binding the parameters is what makes the widths inside the callee
    /// concrete.
    fn bind_arguments(&mut self, func: &ast::Func, invocation: Invocation) {
        for (declared, value) in func.parameters.iter().zip_eq(invocation.params) {
            self.locals.set(&declared.name, Value::Int(value));
        }
        for (formal, actual) in func.args.iter().zip_eq(invocation.args) {
            self.locals.set(&formal.name, actual);
        }
    }

    /// The values an argument can take.
    ///
    /// Returns all values of the type that are consistent with the
    /// partially-known actual argument value.
    fn domain(&self, ty: &ast::Ty, actual: &Value) -> anyhow::Result<Vec<Value>> {
        let mut admitted = Vec::new();
        for value in self.values(ty)? {
            let guard = eval::binop(Ty::Bool, Binop::Eq, actual.clone(), value.clone())?;
            if guard.as_bool() != Some(false) {
                admitted.push(value);
            }
        }
        Ok(admitted)
    }

    /// The values an argument of a type can take.
    ///
    /// An enumeration takes its labels in declaration order, and a bitvector of
    /// literal width every value from zero up. Other types are not supported.
    fn values(&self, ty: &ast::Ty) -> anyhow::Result<Vec<Value>> {
        match ty {
            ast::Ty::Named(enumeration) => {
                let Some(labels) = self.specializer.program.enum_labels(enumeration) else {
                    bail!("its type {enumeration} is not supported");
                };
                ensure!(
                    labels.len() <= SPLIT_LIMIT,
                    "{enumeration} has more labels than the {SPLIT_LIMIT} a split takes"
                );
                Ok(labels
                    .iter()
                    .map(|name| {
                        Value::Label(Label {
                            name: name.clone(),
                            enumeration: enumeration.clone(),
                        })
                    })
                    .collect())
            }
            ast::Ty::Bits(width, _) => {
                let Some(width) = width.as_int() else {
                    bail!("bitvectors of non-literal width are not supported");
                };
                let width = u32::try_from(width).context("a bitvector too wide to hold")?;
                ensure!(
                    width <= SPLIT_LIMIT.ilog2(),
                    "bits({width}) has more values than the {SPLIT_LIMIT} a split takes"
                );
                (0..(1u32 << width))
                    .map(|value| Ok(Value::Bits(BitValue::literal(value, width)?)))
                    .collect()
            }
            ast::Ty::Int(_)
            | ast::Ty::Real
            | ast::Ty::String
            | ast::Ty::Bool
            | ast::Ty::Enum(_)
            | ast::Ty::Tuple(_)
            | ast::Ty::Array(..)
            | ast::Ty::Record(_)
            | ast::Ty::Exception(_)
            | ast::Ty::Collection(_) => bail!("the type is not supported"),
        }
    }

    /// Specializes a callee's body once for each combination of the arguments'
    /// values, the first argument outermost.
    fn dispatch(&mut self, func: &ast::Func, arguments: &[&str]) -> Result<Flow> {
        let Some((argument, inner)) = arguments.split_first() else {
            return self.subprogram(&func.body);
        };

        // Find the argument's type and the value the call bound it to.
        let (Some(formal), Some(actual)) = (func.arg(argument), self.locals.get(argument)) else {
            fail!("split {} on {argument}: no such argument", func.name);
        };
        let actual = actual.clone();

        // Dispatch on the values it can take.
        let values = self
            .domain(&formal.ty, &actual)
            .with_context(|| format!("split {} on {argument}", func.name))?;
        self.dispatch_values(func, argument, &actual, &values, inner)
    }

    /// Dispatches on one argument's values.
    ///
    /// Each value but the last is tested in turn. The last is taken without a
    /// test, since the values cover every case the call allows. Each arm then
    /// dispatches on the remaining arguments.
    fn dispatch_values(
        &mut self,
        func: &ast::Func,
        argument: &str,
        actual: &Value,
        values: &[Value],
        inner: &[&str],
    ) -> Result<Flow> {
        let Some((value, rest)) = values.split_first() else {
            fail!("split on {argument}: no values");
        };
        let case = |this: &mut Self| {
            this.locals.set(argument, value.clone());
            let flow = this.dispatch(func, inner)?;
            // Undo the pin so it does not outlive the arm.
            this.locals.set(argument, actual.clone());
            Ok(flow)
        };
        if rest.is_empty() {
            return case(self);
        }
        let guard = self.compare(Binop::Eq, actual.clone(), value.clone())?;
        self.conditional(guard, case, |this| {
            this.dispatch_values(func, argument, actual, rest, inner)
        })
    }

    /// Runs `body` inside a subprogram's frame, closing it afterwards.
    fn frame<T>(&mut self, name: &str, body: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        if self.stack.len() >= INLINE_DEPTH_LIMIT {
            unsupported!(
                Construct::TooDeep,
                "{name} nested {INLINE_DEPTH_LIMIT} deep"
            );
        }
        self.stack.push(name.to_string());
        self.locals.enter_subprogram();
        let result = body(self).map_err(|stop| stop.located_in(&self.stack));
        self.locals.leave_subprogram();
        self.stack.pop();
        result
    }

    /// Specializes a subprogram's body.
    ///
    /// Primitives are unsupported, since they do not have an ASL body.
    fn subprogram(&mut self, body: &ast::SubprogramBody) -> Result<Flow> {
        match body {
            ast::SubprogramBody::Asl(source) => self.stmt(source),
            ast::SubprogramBody::Primitive { side_effecting: _ } => {
                unsupported!(Construct::NoBody, "a native primitive")
            }
        }
    }

    /// Returns what a body computes, with the statements it emitted collected
    /// separately rather than added to the block being built.
    ///
    /// An operand ASL evaluates only under a condition must not leave its
    /// statements on a path the source guards, so the caller sees them here
    /// instead of finding them already emitted.
    fn emitted<T>(&mut self, body: impl FnOnce(&mut Self) -> Result<T>) -> Result<(T, Vec<Stmt>)> {
        self.builder.open_block();
        let value = body(self);
        let stmts = self.builder.close_block();
        Ok((value?, stmts))
    }

    // Statements.

    fn stmt(&mut self, stmt: &ast::Stmt) -> Result<Flow> {
        match stmt {
            ast::Stmt::Pass | ast::Stmt::Pragma(_, _) => Ok(Flow::Next),
            ast::Stmt::Seq(first, second) => match self.stmt(first)? {
                Flow::Next => self.stmt(second),
                returned @ Flow::Return(_) => Ok(returned),
            },
            ast::Stmt::Decl(_, item, ty, initial) => {
                // A declared type is read for the widths it names, which have
                // to evaluate even where a binding takes the value's own type.
                if let Some(ty) = ty {
                    self.ty(ty)?;
                }
                let Some(initial) = initial else {
                    // The exported tree is type checked, and type checking
                    // rewrites `var x : T;` to initialise it with the base
                    // value of `T`. So reaching here means it no longer does.
                    fail!("a declaration of {} with no initialiser", names_list(item));
                };
                self.define(item, initial)
            }
            ast::Stmt::Assign(lexpr, value) => self.assign(lexpr, value),
            ast::Stmt::Call(call) => self.call_statement(call),
            ast::Stmt::Return(None) => Ok(Flow::Return(None)),
            ast::Stmt::Return(Some(value)) => {
                let value = self.expr(value)?;
                Ok(Flow::Return(Some(value)))
            }
            ast::Stmt::Cond(cond, then, otherwise) => {
                let guard = self.expr(cond)?;
                match guard.as_bool() {
                    Some(holds) => self.block(if holds { then } else { otherwise }),
                    None => self.conditional_statement(guard, then, otherwise),
                }
            }
            ast::Stmt::Assert(condition) => self.assertion(condition),
            ast::Stmt::For {
                index_name,
                start,
                dir,
                end,
                body,
                limit: _,
            } => self.unroll(index_name, start, *dir, end, body),
            ast::Stmt::While(_, _, _) | ast::Stmt::Repeat(_, _, _) => {
                unsupported!(Construct::DynamicLoop, "a loop with no counted bound")
            }
            ast::Stmt::Throw(_, _) | ast::Stmt::Try(_, _, _) => {
                unsupported!(Construct::Exception, "an exception thrown or caught")
            }
            ast::Stmt::Print {
                args: _,
                newline: _,
                debug: _,
            } => unsupported!(Construct::UnhandledStatement, "a print"),
            // The reference writes this at the end of a linearised case chain,
            // where the cases above it are every value the subject can take.
            ast::Stmt::Unreachable => {
                self.builder.emit(Stmt::Unreachable);
                Err(Stop::Halted)
            }
        }
    }

    /// Specializes a conditional the encoding did not decide, which stays one.
    fn conditional_statement(
        &mut self,
        guard: Value,
        then: &ast::Stmt,
        otherwise: &ast::Stmt,
    ) -> Result<Flow> {
        self.conditional(guard, |this| this.block(then), |this| this.block(otherwise))
    }

    /// Specializes a conditional whose arms the two closures specialize.
    ///
    /// Both arms are specialized from the locals as they stand, and the names
    /// they disagree about are bound by the conditional itself.
    fn conditional(
        &mut self,
        guard: Value,
        then: impl FnOnce(&mut Self) -> Result<Flow>,
        otherwise: impl FnOnce(&mut Self) -> Result<Flow>,
    ) -> Result<Flow> {
        // Specialize each arm into a statement list of its own, both starting
        // where the conditional does.
        let before = self.locals.capture();
        let then = self.arm(then)?;
        self.locals.restore(before.clone());
        let otherwise = self.arm(otherwise)?;
        self.locals.restore(before.clone());

        // Refuse a pair with no answer, before anything is built on it.
        //
        // An arm that carries on owes the conditional a value for every name
        // bound, and a returned value has none to give on that path.
        if then.exit.disagrees_about_returning(&otherwise.exit) {
            unsupported!(
                Construct::MixedReturn,
                "one arm returns and the other carries on"
            );
        }

        // Emit the conditional, each arm yielding one value per name it binds.
        //
        // An arm that does not fall through yields nothing at all, which is
        // what leaves a name the other arm decides bound here.
        let joins = self.joins(&before, &then.exit, &otherwise.exit)?;
        let conditional = If::new(
            joins.iter().map(|join| join.field.clone()).collect(),
            guard.into_expr()?,
            then.exit.block(
                then.stmts,
                joins.iter().filter_map(|join| join.then.clone()).collect(),
            ),
            otherwise.exit.block(
                otherwise.stmts,
                joins
                    .iter()
                    .filter_map(|join| join.otherwise.clone())
                    .collect(),
            ),
        )?;
        self.builder.emit(Stmt::If(conditional));

        // Point the pseudocode's names at what it bound, and say where control
        // goes.
        //
        // An arm that halts leaves the other to decide. The two agree in every
        // other pair, since the one that disagrees was refused above.
        let returned = self.rebind(joins)?;
        match (&then.exit, &otherwise.exit) {
            (ArmExit::Halt, ArmExit::Halt) => Err(Stop::Halted),
            (ArmExit::Return(_), _) | (_, ArmExit::Return(_)) => Ok(Flow::Return(returned)),
            _ => Ok(Flow::Next),
        }
    }

    /// Specializes one branch of a conditional into an arm of its own.
    ///
    /// A halt stops the arm rather than the traversal, since the conditional
    /// carries on through its other arm. That is why the flow comes back to be
    /// read here rather than propagating.
    fn arm(&mut self, body: impl FnOnce(&mut Self) -> Result<Flow>) -> Result<Arm> {
        let (flow, stmts) = self.emitted(|this| Ok(body(this)))?;
        let exit = match flow {
            Ok(Flow::Next) => ArmExit::FallThrough(self.locals.capture()),
            Ok(Flow::Return(value)) => ArmExit::Return(value),
            Err(Stop::Halted) => ArmExit::Halt,
            Err(stop @ (Stop::Unsupported(_) | Stop::Failed(_))) => return Err(stop),
        };
        Ok(Arm { stmts, exit })
    }

    /// The names a conditional binds: the locals its arms disagree about, and
    /// the value they hand back.
    fn joins(&mut self, before: &Frame, then: &ArmExit, otherwise: &ArmExit) -> Result<Vec<Join>> {
        let mut joins = self.joined_locals(before, then, otherwise)?;
        joins.extend(self.joined_return(then, otherwise)?);
        Ok(joins)
    }

    /// The locals the arms leave holding different values.
    ///
    /// A name only one arm decides is bound too, since the value it holds may
    /// name locals of that arm, which do not outlive it.
    fn joined_locals(
        &mut self,
        before: &Frame,
        then: &ArmExit,
        otherwise: &ArmExit,
    ) -> Result<Vec<Join>> {
        // What either arm changed, which is where the two can disagree. The
        // set orders them, so what a conditional binds is reproducible.
        let mut changed = BTreeSet::new();
        for frame in [then.frame(), otherwise.frame()].into_iter().flatten() {
            changed.extend(before.differences(frame));
        }

        let mut joins = Vec::new();
        for name in changed {
            let left = then.frame().and_then(|frame| frame.get(name));
            let right = otherwise.frame().and_then(|frame| frame.get(name));
            // Both arms hold the same value, or neither holds one, so the name
            // is what it was.
            if left == right {
                continue;
            }
            let Some(ty) = bound_ty(left, right)? else {
                continue;
            };
            joins.push(Join {
                then: left.map(|value| value.to_expr_at(&ty)).transpose()?,
                otherwise: right.map(|value| value.to_expr_at(&ty)).transpose()?,
                field: Field::new(self.builder.fresh(name), ty),
                source: Source::Local(name.clone()),
            });
        }
        Ok(joins)
    }

    /// The value the conditional hands back, where its arms return one.
    ///
    /// A tuple joins element by element, since a conditional binds names and a
    /// tuple is not one name.
    fn joined_return(&mut self, then: &ArmExit, otherwise: &ArmExit) -> Result<Vec<Join>> {
        let (left, right) = (then.returned(), otherwise.returned());
        let Some(ty) = bound_ty(left, right)? else {
            return Ok(Vec::new());
        };
        let Ty::Tuple(types) = ty else {
            let field = Field::new(self.returned_name()?, ty.clone());
            return Ok(vec![Join {
                then: left.map(|value| value.to_expr_at(&ty)).transpose()?,
                otherwise: right.map(|value| value.to_expr_at(&ty)).transpose()?,
                field,
                source: Source::Returned,
            }]);
        };

        // Take each side apart, and bind one name per element.
        let arity = types.len();
        let left = left.map(|value| elements(value, arity)).transpose()?;
        let right = right.map(|value| elements(value, arity)).transpose()?;
        let mut joins = Vec::new();
        for (index, ty) in types.into_iter().enumerate() {
            let field = Field::new(self.returned_name()?, ty.clone());
            joins.push(Join {
                then: left
                    .map(|values| values[index].to_expr_at(&ty))
                    .transpose()?,
                otherwise: right
                    .map(|values| values[index].to_expr_at(&ty))
                    .transpose()?,
                field,
                source: Source::Element,
            });
        }
        Ok(joins)
    }

    /// A name for the value a subprogram hands back, based on its own name.
    fn returned_name(&mut self) -> Result<Name> {
        let Some(callee) = self.stack.last().cloned() else {
            fail!("a value was returned outside a subprogram");
        };
        Ok(self.builder.fresh(&callee))
    }

    /// Points the pseudocode's names at what the conditional bound, and
    /// returns the value it hands back.
    fn rebind(&mut self, joins: Vec<Join>) -> Result<Option<Value>> {
        let mut returned = None;
        let mut elements = Vec::new();
        for join in joins {
            let value = Value::from_expr(Expr::var(join.field.name, join.field.ty))?;
            match join.source {
                Source::Local(name) => self.locals.set(&name, value),
                Source::Returned => returned = Some(value),
                Source::Element => elements.push(value),
            }
        }
        if !elements.is_empty() {
            returned = Some(Value::Tuple(elements));
        }
        Ok(returned)
    }

    fn block(&mut self, body: &ast::Stmt) -> Result<Flow> {
        self.locals.enter_block();
        let flow = self.stmt(body);
        self.locals.leave_block();
        flow
    }

    fn define(&mut self, item: &ast::LocalDeclItem, initial: &ast::Expr) -> Result<Flow> {
        let value = self.expr(initial)?;
        match item {
            ast::LocalDeclItem::Var(name) => self.bind(name, value)?,
            ast::LocalDeclItem::Tuple(names) => {
                let binders = names.iter().map(|name| Some(name.clone())).collect();
                self.bind_tuple(binders, value)?;
            }
        }
        Ok(Flow::Next)
    }

    /// Binds a name in the pseudocode to a value, emitting a `let` where the
    /// value cannot be repeated at each read.
    fn bind(&mut self, name: &str, value: Value) -> Result<()> {
        // A tuple is bound element by element, so it never takes a name.
        if let Value::Tuple(_) = value {
            self.locals.set(name, value);
            return Ok(());
        }
        let ty = value.ty();
        let named = self.builder.bind_value(name, ty, value)?;
        self.locals.set(name, named);
        Ok(())
    }

    fn bind_tuple(&mut self, names: Vec<Option<Name>>, value: Value) -> Result<()> {
        match value {
            Value::Tuple(parts) => self.bind_elements(names, parts),
            value @ (Value::Int(_)
            | Value::Bool(_)
            | Value::Label(_)
            | Value::Bits(_)
            | Value::Symbolic(_)) => self.destructure(names, value),
        }
    }

    fn bind_elements(&mut self, names: Vec<Option<Name>>, parts: Vec<Value>) -> Result<()> {
        if names.len() != parts.len() {
            fail!("{} names bound from {} elements", names.len(), parts.len());
        }
        for (name, part) in names.into_iter().zip(parts) {
            if let Some(name) = name {
                self.bind(&name, part)?;
            }
        }
        Ok(())
    }

    /// Binds several names from a tuple held as one expression.
    fn destructure(&mut self, names: Vec<Option<Name>>, value: Value) -> Result<()> {
        let Ty::Tuple(parts) = value.ty() else {
            fail!("a destructuring of {}", value.ty());
        };
        if names.len() != parts.len() {
            fail!("{} names bound from {} elements", names.len(), parts.len());
        }

        // Name each element the source binds, and discard the rest.
        let mut binders = Vec::new();
        let mut bindings = Vec::new();
        for (name, ty) in names.into_iter().zip(parts) {
            match name {
                Some(source) => {
                    let bound = self.builder.fresh(&source);
                    binders.push(Binder::Bind(Field::new(bound.clone(), ty.clone())));
                    bindings.push((source, bound, ty));
                }
                None => binders.push(Binder::Discard),
            }
        }

        // Emit the binding, and point the source's names at what it bound.
        self.builder.emit(Stmt::LetTuple(LetTuple {
            binders,
            value: value.into_expr()?,
        }));
        for (source, bound, ty) in bindings {
            let value = Value::from_expr(Expr::var(bound, ty))?;
            self.locals.set(&source, value);
        }
        Ok(())
    }

    fn assign(&mut self, lexpr: &ast::Lexpr, value: &ast::Expr) -> Result<Flow> {
        let assigned = self.expr(value)?;
        match &lexpr.desc {
            ast::LexprDesc::Discard => {
                // If the expression's value is undetermined, it could have an
                // effect, and discarding it is unsound.
                if !assigned.is_known() {
                    unsupported!(
                        Construct::UnhandledStatement,
                        "a discarded {}",
                        assigned.ty()
                    );
                }
                Ok(Flow::Next)
            }
            ast::LexprDesc::Var(name) => self.assign_var(name, assigned),
            ast::LexprDesc::Destructuring(parts) => {
                let names = parts
                    .iter()
                    .map(|part| match &part.desc {
                        ast::LexprDesc::Var(name) => Ok(Some(name.clone())),
                        ast::LexprDesc::Discard => Ok(None),
                        ast::LexprDesc::Destructuring(_)
                        | ast::LexprDesc::Slice(_, _)
                        | ast::LexprDesc::SetArray(_, _)
                        | ast::LexprDesc::SetField(_, _)
                        | ast::LexprDesc::SetFields(_, _, _)
                        | ast::LexprDesc::SetCollectionFields(_, _, _) => {
                            fail!("a destructuring binding something other than a name")
                        }
                    })
                    .collect::<Result<Vec<_>>>()?;

                // Confirm that we only destructure into locals.
                for name in names.iter().flatten() {
                    if !self.storage(name)?.is_local() {
                        unsupported!(
                            Construct::UnhandledStatement,
                            "a destructuring assignment to {name}"
                        );
                    }
                }
                self.bind_tuple(names, assigned)?;
                Ok(Flow::Next)
            }
            ast::LexprDesc::SetCollectionFields(state, fields, _) => {
                self.write_state(state, Access::Fields(fields.clone()), assigned)
            }
            ast::LexprDesc::Slice(base, slices) => self.assign_slice(base, slices, &assigned),
            ast::LexprDesc::SetArray(_, _) => {
                unsupported!(Construct::Array, "a write into an array")
            }
            ast::LexprDesc::SetField(_, _) | ast::LexprDesc::SetFields(_, _, _) => {
                unsupported!(Construct::RecordValue, "a write into a record field")
            }
        }
    }

    /// Assigns to a name: a local is rebound, and a global is written as
    /// machine state.
    fn assign_var(&mut self, name: &str, value: Value) -> Result<Flow> {
        let writes_state = match self.storage(name)? {
            Storage::Local(_) => false,
            Storage::Global => true,
            Storage::Constant(_) => fail!("an assignment to the constant {name}"),
        };
        if !writes_state {
            self.bind(name, value)?;
            return Ok(Flow::Next);
        }
        self.write_state(name, Access::Whole, value)
    }

    /// Writes a value into part of a local.
    ///
    /// The result stays a value rather than becoming a statement, so a loop
    /// that fills a result a piece at a time comes out as one concatenation
    /// instead of one assignment per piece.
    fn assign_slice(
        &mut self,
        base: &ast::Lexpr,
        slices: &[ast::Slice],
        assigned: &Value,
    ) -> Result<Flow> {
        let ast::LexprDesc::Var(name) = &base.desc else {
            unsupported!(
                Construct::UnhandledStatement,
                "a write into part of an expression"
            );
        };
        let [slice] = slices else {
            unsupported!(
                Construct::UnhandledStatement,
                "a write into several runs at once"
            );
        };

        // The run written, and the bits written into it, have to agree.
        let bounds = self.bounds(slice)?;
        let Some(value) = assigned.as_bits() else {
            fail!("a write of {} into part of {name}", assigned.ty());
        };
        if value.width() != bounds.width {
            fail!(
                "{} bits written into a run of {}",
                value.width(),
                bounds.width
            );
        }

        // Splice them into what the local already holds.
        let Some(current) = self.locals.get(name) else {
            fail!("a write into part of {name}, which is not a local");
        };
        let Some(current) = current.as_bits() else {
            fail!("{name} holds {} rather than a bitvector", current.ty());
        };
        let written = self.splice(current, bounds, value)?;
        self.locals.set(name, written);
        Ok(Flow::Next)
    }

    /// Splice a run of bits into a bitvector.
    fn splice(&self, current: &BitValue, bounds: SliceBounds, value: &BitValue) -> Result<Value> {
        // When the offset is fixed, the splice can be handled by the segmented
        // representation of bitvectors.
        let offset = match bounds.offset {
            Offset::Fixed(offset) => return Ok(Value::Bits(current.splice(offset, value)?)),
            Offset::Symbolic(offset) => offset,
        };

        // Otherwise, we construct the splice with bitwise operations.  First,
        // shift the bits up to the position, and a mask of the same width with
        // them.
        let width = current.width();
        let ty = Ty::Bits(width);
        let placed = self.place(value, width, &offset)?;
        let mask = self.place(&BitValue::ones(bounds.width), width, &offset)?;

        // Combine them as `(current AND NOT mask) OR placed`.
        let kept = eval::binop(
            ty.clone(),
            Binop::And,
            Value::Bits(current.clone()),
            eval::unop(ty.clone(), Unop::Not, mask)?,
        )?;
        Ok(eval::binop(ty, Binop::Or, kept, placed)?)
    }

    /// Bits widened and shifted up to a position known only at runtime.
    fn place(&self, bits: &BitValue, width: u32, offset: &Expr) -> Result<Value> {
        let widened = bits.extend(width, Fill::Zeros)?;
        self.shift(Primitive::Lsl, widened, offset.clone())
    }

    /// Specializes an assertion: one proved true is dropped, one proved false
    /// is a failure, and one left open is emitted.
    fn assertion(&mut self, condition: &ast::Expr) -> Result<Flow> {
        let value = self.expr(condition)?;
        match value.as_bool() {
            Some(true) => Ok(Flow::Next),
            Some(false) => fail!("the target profile proves an assertion false"),
            None => {
                self.builder.emit(Stmt::Assert(value.into_expr()?));
                Ok(Flow::Next)
            }
        }
    }

    /// Specializes a counted loop once for each value of its index.
    ///
    /// The bounds have to be known. Unrolling is what makes the slice offsets
    /// inside the body literal.
    fn unroll(
        &mut self,
        index: &str,
        start: &ast::Expr,
        dir: ast::ForDirection,
        end: &ast::Expr,
        body: &ast::Stmt,
    ) -> Result<Flow> {
        // Evaluate both bounds, which the encoding must determine.
        let first = self.expr(start)?;
        let last = self.expr(end)?;
        let (Some(first), Some(last)) = (first.as_int(), last.as_int()) else {
            unsupported!(
                Construct::DynamicLoop,
                "{} to {}",
                describe(&first),
                describe(&last)
            );
        };
        let (first, last) = (first.clone(), last.clone());

        // Count the iterations. Both ends are inclusive, and a range that runs
        // backwards is empty rather than an error, which is how the
        // architecture writes a loop over a list that may hold nothing.
        let span = match dir {
            ast::ForDirection::Up => &last - &first,
            ast::ForDirection::Down => &first - &last,
        };
        let trips = match u32::try_from(&span) {
            Ok(span) => span.saturating_add(1),
            Err(_) if span < BigInt::ZERO => 0,
            Err(_) => unsupported!(Construct::LoopTooLong, "{span} iterations"),
        };
        if trips > UNROLL_LIMIT {
            unsupported!(Construct::LoopTooLong, "{trips} iterations");
        }

        // Take the values the index runs through.
        let steps: Vec<BigInt> = (0..trips)
            .map(|trip| match dir {
                ast::ForDirection::Up => &first + trip,
                ast::ForDirection::Down => &first - trip,
            })
            .collect();

        // Specialize the body once per value. ASL scopes the index to the loop,
        // so it is bound in a scope of the loop's own, and the body takes one
        // of its own on each pass.
        self.locals.enter_block();
        let flow = self.iterate(index, &steps, body);
        self.locals.leave_block();
        flow
    }

    fn iterate(&mut self, index: &str, steps: &[BigInt], body: &ast::Stmt) -> Result<Flow> {
        for step in steps {
            self.locals.set(index, Value::Int(step.clone()));
            match self.block(body)? {
                Flow::Next => {}
                returned @ Flow::Return(_) => return Ok(returned),
            }
        }
        Ok(Flow::Next)
    }

    // Calls.

    fn call_statement(&mut self, call: &ast::Call) -> Result<Flow> {
        match call.call_type {
            SubprogramType::Procedure => {
                let invocation = self.invocation(call)?;
                self.procedure(invocation)?;
                Ok(Flow::Next)
            }
            // A setter is written as an assignment and desugars to a call whose
            // first argument is the value assigned.
            SubprogramType::Setter => self.setter(call),
            SubprogramType::Function | SubprogramType::Getter => fail!(
                "{} returns a value and was called for its effect",
                call.name
            ),
        }
    }

    /// Specializes a procedure call according to its callee's policy.
    fn procedure(&mut self, invocation: Invocation) -> Result<()> {
        let name = invocation.name.clone();
        match self.policy(&name)? {
            Policy::Undefined => {
                self.builder.emit(Stmt::Undefined);
                Err(Stop::Halted)
            }
            // Every primitive is pure, so calling one for its effect is
            // meaningless.
            Policy::Primitive(op) => {
                fail!("the primitive {} was called for its effect", op.name())
            }
            Policy::Split(split) => finished(&name, &self.split(invocation, split)?),
            Policy::Inline => finished(&name, &self.inline(invocation)?),
            Policy::Boundary => match self.emit_call(invocation)? {
                Effect::NoReturn => Err(Stop::Halted),
                Effect::Pure | Effect::ReadOnly | Effect::Unrestricted => Ok(()),
            },
        }
    }

    /// Emits a call made for its effect, and returns the effect it carries.
    fn emit_call(&mut self, invocation: Invocation) -> Result<Effect> {
        let effect = self.effect(&invocation.name);
        self.builder.emit(Stmt::Call(Call {
            callee: self.callee(&invocation.name)?,
            effect,
            params: invocation.params,
            args: exprs(invocation.args)?,
        }));
        Ok(effect)
    }

    /// Specializes a setter call, which the source writes as an assignment.
    fn setter(&mut self, call: &ast::Call) -> Result<Flow> {
        let mut invocation = self.invocation(call)?;
        if invocation.args.is_empty() {
            fail!(
                "the setter {} was called with no value to write",
                invocation.name
            );
        }
        match self.policy(&invocation.name)? {
            Policy::Boundary => {
                // The reference desugars a setter to take the assigned value
                // as its first argument, ahead of the accessor's own.
                let value = invocation.args.remove(0);
                self.builder.emit(Stmt::Assign(Assign {
                    callee: self.callee(&invocation.name)?,
                    params: invocation.params,
                    args: exprs(invocation.args)?,
                    value: value.into_expr()?,
                }));
            }
            // Otherwise, the setter desugars to a procedure call.
            Policy::Undefined | Policy::Primitive(_) | Policy::Split(_) | Policy::Inline => {
                self.procedure(invocation)?;
            }
        }
        Ok(Flow::Next)
    }

    /// Specializes a call in expression position, at the type the node carries.
    fn call_expr(&mut self, call: &ast::Call, node: &ast::Expr) -> Result<Value> {
        let invocation = self.invocation(call)?;
        match self.policy(&invocation.name)? {
            Policy::Primitive(op) => {
                // Take the value where the arguments determine one. Otherwise
                // the call stays, emitted below.
                if let Some(value) = eval::primitive(op, &invocation.params, &invocation.args)? {
                    return Ok(value);
                }
            }
            Policy::Inline => return returned(&call.name, self.inline(invocation)?),
            Policy::Split(split) => return returned(&call.name, self.split(invocation, split)?),
            // `Undefined` returns nothing, so ASL cannot call it for a value.
            Policy::Undefined => fail!("{} was called for a value", invocation.name),
            Policy::Boundary => {}
        }

        // The call stays, at the type the node carries.
        let ty = self.ty_of(node)?;
        let call = Call {
            callee: self.callee(&invocation.name)?,
            effect: self.effect(&invocation.name),
            params: invocation.params,
            args: exprs(invocation.args)?,
        };
        Ok(Value::from_expr(Expr::call(ty, call))?)
    }

    fn invocation(&mut self, call: &ast::Call) -> Result<Invocation> {
        // A width parameter must come out a number, since the semantics
        // carry widths as numbers.
        let mut params = Vec::new();
        for param in &call.params {
            let value = self.expr(param)?;
            let Some(number) = value.as_int() else {
                unsupported!(
                    Construct::DynamicWidth,
                    "{} at {}",
                    call.name,
                    describe(&value)
                );
            };
            params.push(number.clone());
        }

        // An argument may come out anything, including an expression, since a
        // kept call carries it as one.
        let args = call
            .args
            .iter()
            .map(|arg| self.expr(arg))
            .collect::<Result<Vec<_>>>()?;
        Ok(Invocation {
            name: call.name.clone(),
            params,
            args,
        })
    }

    /// What specialization does with a call to a name.
    fn policy(&self, name: &str) -> Result<Policy> {
        Ok(self.specializer.policies.policy(self.source_name(name)?))
    }

    fn callee(&self, name: &str) -> Result<FuncName> {
        Ok(FuncName::from_resolution(self.resolve(name)?))
    }

    fn source_name(&self, name: &str) -> Result<&Name> {
        Ok(self.resolve(name)?.name())
    }

    fn resolve(&self, name: &str) -> Result<&Resolution> {
        match self.specializer.program.resolve(name) {
            Some(resolution) => Ok(resolution),
            None => fail!("the export declares no subprogram {name}"),
        }
    }

    fn effect(&self, name: &str) -> Effect {
        Effect::from_asl(
            self.specializer
                .program
                .func(name)
                .and_then(|func| func.qualifier),
        )
    }

    // Expressions.

    fn expr(&mut self, expr: &ast::Expr) -> Result<Value> {
        match &expr.desc {
            ast::ExprDesc::Literal(literal) => self.literal(literal, expr),
            ast::ExprDesc::Var(name) => self.variable(name, expr),
            ast::ExprDesc::Atc(inner, ty) => self.atc(inner, ty),
            ast::ExprDesc::Binop(op, left, right) => self.binary(*op, left, right, expr),
            ast::ExprDesc::Unop(op, inner) => self.unary(*op, inner, expr),
            ast::ExprDesc::Call(call) => self.call_expr(call, expr),
            ast::ExprDesc::Slice(base, slices) => self.slice(base, slices),
            ast::ExprDesc::Cond(cond, then, otherwise) => {
                let guard = self.expr(cond)?;
                match guard.as_bool() {
                    Some(holds) => self.expr(if holds { then } else { otherwise }),
                    None => self.conditional_expr(guard, then, otherwise),
                }
            }
            ast::ExprDesc::GetField(base, field) => self.get_field(base, field, expr),
            ast::ExprDesc::GetFields(base, fields) => self.get_fields(base, fields, expr),
            ast::ExprDesc::GetCollectionFields(state, fields) => {
                self.read_state(state, Access::Fields(fields.clone()), expr)
            }
            ast::ExprDesc::GetItem(base, index) => self.get_item(base, *index),
            ast::ExprDesc::Tuple(parts) => Ok(Value::Tuple(
                parts
                    .iter()
                    .map(|part| self.expr(part))
                    .collect::<Result<Vec<_>>>()?,
            )),
            ast::ExprDesc::Arbitrary(_) => {
                let ty = self.ty_of(expr)?;
                Ok(Value::from_expr(Expr::new(ty, ExprKind::Arbitrary))?)
            }
            ast::ExprDesc::Pattern(subject, matcher) => self.pattern(subject, matcher),
            ast::ExprDesc::Record(_, _) => {
                unsupported!(Construct::RecordValue, "a record built in the pseudocode")
            }
            ast::ExprDesc::GetArray(_, _) => unsupported!(Construct::Array, "a read of an array"),
            ast::ExprDesc::Array { .. } => unsupported!(Construct::Array, "an array built"),
        }
    }

    /// Specializes a conditional in expression position, which becomes the
    /// same node bound to one name.
    ///
    /// ASL has no assignment in an expression, so the arms cannot disagree
    /// about a local and only the value joins.
    fn conditional_expr(
        &mut self,
        guard: Value,
        then: &ast::Expr,
        otherwise: &ast::Expr,
    ) -> Result<Value> {
        let (then_value, then_stmts) = self.emitted(|this| this.expr(then))?;
        let (otherwise_value, otherwise_stmts) = self.emitted(|this| this.expr(otherwise))?;

        // If both sides emit no statements and produce the same value, the
        // conditional collapses into that value.
        if then_stmts.is_empty()
            && otherwise_stmts.is_empty()
            && then_value.agrees(&otherwise_value) == Some(true)
        {
            return Ok(then_value);
        }
        let ty = typing::join(&then_value.ty(), &otherwise_value.ty())?;
        let then = Block::yielding(then_stmts, vec![then_value.to_expr_at(&ty)?]);
        let otherwise = Block::yielding(otherwise_stmts, vec![otherwise_value.to_expr_at(&ty)?]);
        self.chosen(guard, ty, then, otherwise)
    }

    /// Emits a conditional in expression position, bound to a fresh name.
    fn chosen(&mut self, guard: Value, ty: Ty, then: Block, otherwise: Block) -> Result<Value> {
        // The pseudocode gives the value no name of its own.
        let name = self.builder.fresh("chosen");
        let conditional = If::new(
            vec![Field::new(name.clone(), ty.clone())],
            guard.into_expr()?,
            then,
            otherwise,
        )?;
        self.builder.emit(Stmt::If(conditional));
        Ok(Value::from_expr(Expr::var(name, ty))?)
    }

    /// A value at the type the source asserted for it.
    ///
    /// Most of these need nothing: the type already holds the value, so the
    /// value is returned as it is. The rest keep the conversion, and the check
    /// it makes happens at runtime.
    fn atc(&mut self, inner: &ast::Expr, asserted: &ast::Ty) -> Result<Value> {
        let value = self.expr(inner)?;
        let ty = self.ty(asserted)?;
        let own = value.ty();

        // ASL converts within a kind, so the reference would have rejected a
        // conversion between two. Reaching one means specialization derived
        // the wrong type for the value.
        if !ty.same_kind(&own) {
            fail!("a conversion of {own} to {ty}");
        }

        // A type covering the value's own holds it whatever it turns out to be.
        if typing::covers(&ty, &own) {
            return Ok(value);
        }

        // A value the encoding fixes takes that value for its type, 42 giving
        // `integer{42}`, so the check above ran over the number itself and the
        // asserted type does not hold it.
        if value.is_known() {
            fail!("{ty} does not hold {}", describe(&value));
        }
        Ok(Value::from_expr(Expr::atc(ty, value.into_expr()?))?)
    }

    fn literal(&mut self, literal: &ast::Literal, node: &ast::Expr) -> Result<Value> {
        Ok(match literal {
            ast::Literal::Int(number) => Value::Int(number.clone()),
            ast::Literal::Bool(flag) => Value::Bool(*flag),
            ast::Literal::BitVector(bits) => {
                let width = u32::try_from(bits.width()).expect("a literal's width fits a u32");
                Value::Bits(BitValue::literal(bits.value(), width)?)
            }
            ast::Literal::String(text) => {
                Value::Symbolic(Expr::new(Ty::Str, ExprKind::Str(text.clone())))
            }
            ast::Literal::Label(name) => Value::Label(self.label(name, node)?),
            ast::Literal::Real(_) => unsupported!(Construct::UnhandledType, "a real literal"),
        })
    }

    fn label(&mut self, name: &str, node: &ast::Expr) -> Result<Label> {
        let Some(ast::Ty::Named(enumeration)) = node.ty.as_ref() else {
            unsupported!(Construct::UnhandledType, "the label {name} has no type");
        };
        Ok(Label {
            name: name.to_string(),
            enumeration: enumeration.clone(),
        })
    }

    /// Specializes a name, which is a local, a folded constant, or a read of
    /// machine state.
    fn variable(&mut self, name: &str, node: &ast::Expr) -> Result<Value> {
        let constant = match self.storage(name)? {
            Storage::Local(value) => return Ok(value.clone()),
            Storage::Constant(literal) => Some(literal.clone()),
            Storage::Global => None,
        };

        // A constant is its value. Anything else is machine state, which
        // specializes to a read.
        if let Some(literal) = constant {
            return self.literal(&literal, node);
        }
        self.read_state(name, Access::Whole, node)
    }

    /// The storage a name refers to, with locals shadowing the program's
    /// globals.
    fn storage(&self, name: &str) -> Result<Storage<'_>> {
        if let Some(value) = self.locals.get(name) {
            return Ok(Storage::Local(value));
        }
        if let Some(literal) = self.specializer.program.constant(name) {
            return Ok(Storage::Constant(literal));
        }
        match self
            .specializer
            .program
            .global(name)
            .map(|global| global.keyword)
        {
            Some(GlobalDeclKeyword::Var | GlobalDeclKeyword::Config | GlobalDeclKeyword::Let) => {
                Ok(Storage::Global)
            }
            // A constant the export gives no value would otherwise be read as
            // machine state, which is a different thing entirely.
            Some(GlobalDeclKeyword::Constant) => {
                fail!("the export gives the constant {name} no value")
            }
            None => fail!("{name} names nothing the program declares"),
        }
    }

    /// Specializes a read of machine state.
    ///
    /// Reading state fixed by the target machine profile returns the fixed
    /// constant value.
    fn read_state(&mut self, state: &str, access: Access, node: &ast::Expr) -> Result<Value> {
        let ty = self.ty_of(node)?;
        if let Some(value) = self.specializer.fixed_globals.read(state, &access) {
            return Ok(value);
        }
        Ok(Value::from_expr(Expr::read(state, access, ty))?)
    }

    /// Specializes a write of machine state.
    ///
    /// Writes to state fixed by the target machine profile are considered an
    /// error.
    fn write_state(&mut self, state: &str, access: Access, value: Value) -> Result<Flow> {
        if self.specializer.fixed_globals.holds_any(state, &access) {
            fail!(
                "write to state {} fixed by the profile",
                Fields::new(state, &access)
            );
        }
        self.builder.emit(Stmt::Write(Write {
            state: state.to_string(),
            access,
            value: value.into_expr()?,
        }));
        Ok(Flow::Next)
    }

    fn binary(
        &mut self,
        op: ast::Binop,
        left: &ast::Expr,
        right: &ast::Expr,
        node: &ast::Expr,
    ) -> Result<Value> {
        // Concatenation joins segments rather than applying an operator, so a
        // run of known bits beside a variable field stays one value.
        if op == ast::Binop::BvConcat {
            let left = self.concat_operand(left)?;
            let right = self.concat_operand(right)?;
            return Ok(Value::Bits(BitValue::join([left, right])));
        }
        let op = Binop::from_asl(op).map_err(|err| {
            Stop::Unsupported(Unsupported::new(
                Construct::UnhandledOperator,
                format!("{err:#}"),
            ))
        })?;
        if let Some(behavior) = ShortCircuit::of(op) {
            return self.short_circuit(op, behavior, left, right);
        }
        let left = self.expr(left)?;
        let right = self.expr(right)?;
        let ty = match node.ty {
            Some(_) => self.ty_of(node)?,
            // ASL leaves some expressions untyped, such as widths and
            // constraint bounds within a type.  In this case, we fallback to
            // inferring the type from the operation.
            None => typing::binop(op, &left.ty(), &right.ty())?,
        };
        Ok(eval::binop(ty, op, left, right)?)
    }

    /// Specializes a short-circuiting operator, whose right operand ASL
    /// evaluates only where the left does not decide the answer.
    fn short_circuit(
        &mut self,
        op: Binop,
        behavior: ShortCircuit,
        left: &ast::Expr,
        right: &ast::Expr,
    ) -> Result<Value> {
        let guard = self.expr(left)?;
        match (behavior, guard.as_bool()) {
            (ShortCircuit::And, Some(false)) => return Ok(Value::Bool(false)),
            (ShortCircuit::Or, Some(true)) | (ShortCircuit::Implies, Some(false)) => {
                return Ok(Value::Bool(true));
            }
            // The left operand decided nothing, so the result is the right
            // one, evaluated in place.
            (_, Some(_)) => return self.expr(right),
            (_, None) => {}
        }

        // An operand that emits no statements has no effect to guard, so the
        // semantics keep the operator.
        let (value, guarded) = self.emitted(|this| this.expr(right))?;
        if guarded.is_empty() {
            return Ok(eval::binop(Ty::Bool, op, guard, value)?);
        }

        // Emitted statements have to run under a conditional guard. The
        // equivalent conditional depends on the operator's short-circuiting
        // behavior.
        let operand = Block::yielding(guarded, vec![value.to_expr_at(&Ty::Bool)?]);
        let constant = |value| Block::yielding(Vec::new(), vec![Expr::bool(value)]);
        let (then, otherwise) = match behavior {
            ShortCircuit::And => (operand, constant(false)),
            ShortCircuit::Or => (constant(true), operand),
            ShortCircuit::Implies => (operand, constant(true)),
        };
        self.chosen(guard, Ty::Bool, then, otherwise)
    }

    fn unary(&mut self, op: ast::Unop, inner: &ast::Expr, node: &ast::Expr) -> Result<Value> {
        let op = Unop::from_asl(op);
        let value = self.expr(inner)?;
        let ty = match node.ty {
            Some(_) => self.ty_of(node)?,
            None => typing::unop(op, &value.ty())?,
        };
        Ok(eval::unop(ty, op, value)?)
    }

    fn concat_operand(&mut self, expr: &ast::Expr) -> Result<BitValue> {
        let value = self.expr(expr)?;
        match value.as_bits() {
            Some(bits) => Ok(bits.clone()),
            None => fail!("a concatenation of {}", value.ty()),
        }
    }

    fn slice(&mut self, base: &ast::Expr, slices: &[ast::Slice]) -> Result<Value> {
        let value = self.expr(base)?;
        let mut parts = Vec::new();
        for slice in slices {
            let bounds = self.bounds(slice)?;
            parts.push(self.extract(&value, bounds)?);
        }
        Ok(Value::Bits(BitValue::join(parts)))
    }

    /// Extract a range of bits from a value, at bounds whose offset may be
    /// symbolic.
    fn extract(&self, value: &Value, bounds: SliceBounds) -> Result<BitValue> {
        match bounds.offset {
            // When the offset is fixed, the extraction can be handled by the
            // segmented representation of bitvectors.
            Offset::Fixed(offset) => extract_range(value, BitRange::new(offset, bounds.width)),

            // A symbolic offset is rewritten as a shift and a slice at zero.
            // The shift is a primitive call, in which the shift amount taken
            // from the offset may be symbolic. A single bit stays an index, as
            // ASL writes it.
            Offset::Symbolic(offset) => {
                let Some(bits) = value.as_bits() else {
                    unsupported!(
                        Construct::DynamicSlice,
                        "a slice of {} at a position known only at runtime",
                        value.ty()
                    );
                };
                if bounds.width == 1 {
                    let bit = Bit {
                        value: Box::new(bits.clone().into_expr()?),
                        index: Box::new(offset),
                    };
                    let expr = Expr::new(Ty::Bits(1), ExprKind::Bit(bit));
                    return Ok(BitValue::from_expr(expr)?);
                }
                let shifted = self.shift(Primitive::Lsr, bits.clone(), offset)?;
                extract_range(&shifted, BitRange::new(0, bounds.width))
            }
        }
    }

    fn bounds(&mut self, slice: &ast::Slice) -> Result<SliceBounds> {
        let (offset, width) = match slice {
            // `[i]` takes one bit at `i`.
            ast::Slice::Single(index) => (self.expr(index)?, Value::int(1)),
            // `[hi:lo]` takes `hi - lo + 1` bits at `lo`.
            ast::Slice::Range(high, low) => {
                let high = self.expr(high)?;
                let low = self.expr(low)?;
                let span = eval::binop(Ty::int(), Binop::Sub, high, low.clone())?;
                let width = eval::binop(Ty::int(), Binop::Add, span, Value::int(1))?;
                (low, width)
            }
            // `[off +: len]` takes `len` bits at `off`.
            ast::Slice::Length(offset, length) => (self.expr(offset)?, self.expr(length)?),
            // `[factor *: len]` takes `len` bits at `factor * len`.
            ast::Slice::Star(factor, length) => {
                let factor = self.expr(factor)?;
                let length = self.expr(length)?;
                let offset = eval::binop(Ty::int(), Binop::Mul, factor, length.clone())?;
                (offset, length)
            }
        };

        // Width must be fixed by the encoding.
        let Some(number) = width.as_int() else {
            unsupported!(
                Construct::DynamicSlice,
                "a slice of {} bits",
                describe(&width)
            );
        };
        let width = u32::try_from(number).with_context(|| format!("a slice of {number} bits"))?;
        Ok(SliceBounds {
            offset: Offset::from_value(offset)?,
            width,
        })
    }

    /// Shifts a bitvector by a symbolic amount.
    ///
    /// The standard library defines a shift by any amount, so one past the
    /// width comes out as zeros rather than as an error.
    fn shift(&self, op: Primitive, bits: BitValue, places: Expr) -> Result<Value> {
        let width = bits.width();
        let name = op.name();
        let call = Call {
            callee: self.callee(name)?,
            effect: self.effect(name),
            params: vec![width.into()],
            args: vec![bits.into_expr()?, places],
        };
        Ok(Value::from_expr(Expr::call(Ty::Bits(width), call))?)
    }

    /// Specializes a read of a record field.
    fn get_field(&mut self, base: &ast::Expr, field: &str, node: &ast::Expr) -> Result<Value> {
        let value = self.expr(base)?;
        let ty = self.ty_of(node)?;
        Ok(Value::from_expr(Expr::new(
            ty,
            ExprKind::GetField(GetField {
                value: Box::new(value.into_expr()?),
                field: field.to_string(),
            }),
        ))?)
    }

    /// Specializes a read of several named fields.
    fn get_fields(
        &mut self,
        base: &ast::Expr,
        fields: &[ast::Identifier],
        node: &ast::Expr,
    ) -> Result<Value> {
        // A read of several fields of machine state is one read naming them.
        if let ast::ExprDesc::Var(state) = &base.desc {
            let reads_state = matches!(self.storage(state)?, Storage::Global);
            if reads_state {
                return self.read_state(state, Access::Fields(fields.to_vec()), node);
            }
        }
        unsupported!(
            Construct::RecordValue,
            "a read of {} record fields",
            fields.len()
        )
    }

    /// Returns one element of a tuple built during specialization.
    fn get_item(&mut self, base: &ast::Expr, index: usize) -> Result<Value> {
        let value = self.expr(base)?;
        let Some(parts) = value.as_tuple() else {
            unsupported!(
                Construct::UnhandledExpression,
                "an element of a {} that is not built here",
                value.ty()
            );
        };
        match parts.get(index) {
            Some(part) => Ok(part.clone()),
            None => fail!("element {index} of a tuple of {}", parts.len()),
        }
    }

    /// Specializes a pattern test, desugaring it into semantics IR operators.
    fn pattern(&mut self, subject: &ast::Expr, matcher: &ast::PatternMatcher) -> Result<Value> {
        let value = self.expr(subject)?;
        let mut matched: Option<Value> = None;
        for pattern in &matcher.patterns {
            let one = self.matches(&value, pattern)?;
            matched = Some(match matched {
                None => one,
                Some(before) => self.compare(Binop::Bor, before, one)?,
            });
        }
        let matched = matched.unwrap_or(Value::Bool(false));
        match matcher.sign {
            ast::PatternSign::Positive => Ok(matched),
            ast::PatternSign::Negative => Ok(eval::unop(Ty::Bool, Unop::Bnot, matched)?),
        }
    }

    /// Specializes one alternative of a pattern to a boolean.
    fn matches(&mut self, subject: &Value, pattern: &ast::Pattern) -> Result<Value> {
        match pattern {
            ast::Pattern::All => Ok(Value::Bool(true)),
            ast::Pattern::Single(value) => {
                let other = self.expr(value)?;
                self.compare(Binop::Eq, subject.clone(), other)
            }
            // Both spellings are the reference implementation's: `Geq` and `Ge`
            // mean `>=`, `Leq` and `Le` mean `<=`.
            ast::Pattern::Geq(bound) => {
                let bound = self.expr(bound)?;
                self.compare(Binop::Ge, subject.clone(), bound)
            }
            ast::Pattern::Leq(bound) => {
                let bound = self.expr(bound)?;
                self.compare(Binop::Le, subject.clone(), bound)
            }
            ast::Pattern::Range(low, high) => {
                let low = self.expr(low)?;
                let high = self.expr(high)?;
                let above = self.compare(Binop::Ge, subject.clone(), low)?;
                let below = self.compare(Binop::Le, subject.clone(), high)?;
                self.compare(Binop::Band, above, below)
            }
            ast::Pattern::Mask(mask) => self.masked(subject, mask),
        }
    }

    /// Specializes a mask test, comparing only the bits the mask pins.
    fn masked(&mut self, subject: &Value, mask: &ast::Mask) -> Result<Value> {
        let Some(bits) = subject.as_bits() else {
            unsupported!(
                Construct::UnhandledExpression,
                "a mask over {}",
                subject.ty()
            );
        };

        // Type checking should ensure a mask of the correct width.
        let width = u32::try_from(mask.width()).expect("a mask's width fits a u32");
        if width != bits.width() {
            fail!("a mask of {width} bits against {} bits", bits.width());
        }

        // A mask pinning no bit matches everything.
        let pinned = mask.pinned();
        if pinned == BigUint::ZERO {
            return Ok(Value::Bool(true));
        }

        // Otherwise compare the bits it pins against the values it pins them to.
        let pinned = Value::bits(pinned, width)?;
        let masked = eval::binop(Ty::Bits(width), Binop::And, subject.clone(), pinned)?;
        self.compare(Binop::Eq, masked, Value::bits(mask.value(), width)?)
    }

    fn compare(&mut self, op: Binop, left: Value, right: Value) -> Result<Value> {
        Ok(eval::binop(Ty::Bool, op, left, right)?)
    }

    // Types.

    /// Returns the type the reference inferred for a node.
    fn ty_of(&mut self, node: &ast::Expr) -> Result<Ty> {
        let Some(ty) = node.ty.as_ref() else {
            fail!("a {} carries no inferred type", expr_noun(node));
        };
        self.ty(ty)
    }

    /// Specializes a type into a concrete semantics type.
    fn ty(&mut self, ty: &ast::Ty) -> Result<Ty> {
        let (converted, emitted) = self.emitted(|this| this.convert_ty(ty))?;
        // Every expression a type depends on is symbolically evaluable, so ASL
        // evaluates none of them in place. The semantics have no form for one
        // that emitted a statement, which a conditional in a constraint bound
        // does.
        if !emitted.is_empty() {
            unsupported!(
                Construct::DynamicType,
                "a type emitting {} statements",
                emitted.len()
            );
        }
        Ok(converted)
    }

    /// Converts a type, evaluating the widths and bounds written inside it.
    fn convert_ty(&mut self, ty: &ast::Ty) -> Result<Ty> {
        let program = self.specializer.program;
        Ok(match ty {
            ast::Ty::Bits(width, _) => Ty::Bits(self.bitvector_width(width)?),
            ast::Ty::Int(constraint) => Ty::Int(self.constraint(constraint)?),
            ast::Ty::Bool => Ty::Bool,
            ast::Ty::String => Ty::Str,
            ast::Ty::Tuple(parts) => Ty::Tuple(
                parts
                    .iter()
                    .map(|part| self.ty(part))
                    .collect::<Result<Vec<_>>>()?,
            ),
            // A name standing for a bitvector becomes the bitvector, since the
            // semantics need its width. Any other name is carried as it is.
            ast::Ty::Named(name) => match program.named_type(name) {
                Some(ast::Ty::Bits(width, _)) => Ty::Bits(self.bitvector_width(width)?),
                Some(_) | None => Ty::Named(name.clone()),
            },
            ast::Ty::Enum(_) | ast::Ty::Record(_) | ast::Ty::Exception(_) => {
                unsupported!(
                    Construct::UnhandledType,
                    "a record or enumeration written inline"
                )
            }
            ast::Ty::Collection(_) => unsupported!(Construct::UnhandledType, "a collection"),
            ast::Ty::Real => unsupported!(Construct::UnhandledType, "a real"),
            ast::Ty::Array(_, _) => unsupported!(Construct::Array, "an array type"),
        })
    }

    /// The width a bitvector type names, which the encoding must determine.
    fn bitvector_width(&mut self, width: &ast::Expr) -> Result<u32> {
        let value = self.expr(width)?;
        let Some(number) = value.as_int().and_then(|number| u32::try_from(number).ok()) else {
            unsupported!(Construct::DynamicWidth, "{}", describe(&value));
        };
        Ok(number)
    }

    /// An integer's constraint, as the union the reference wrote.
    ///
    /// A bound we cannot evaluate widens the whole type to a plain `integer`.
    /// The value is unchanged and a wider binding still holds it, so we lose
    /// information but not coverage.
    fn constraint(&mut self, constraint: &ast::ConstraintKind) -> Result<ConstraintKind> {
        let constraints = match constraint {
            ast::ConstraintKind::WellConstrained(constraints) => constraints,
            // A plain `integer` needs nothing. `integer{N}` widens: N may be a
            // free variable of the semantics, and constraints here hold
            // numbers, so we cannot write it exactly.
            ast::ConstraintKind::UnConstrained | ast::ConstraintKind::Parameterized(_) => {
                return Ok(ConstraintKind::UnConstrained);
            }
            // We expect that an `integer{-}` should have been filled by type checking.
            ast::ConstraintKind::PendingConstrained => {
                fail!("an integer constraint left to be inferred")
            }
        };
        let mut kept = Vec::new();
        for constraint in constraints {
            match constraint {
                ast::IntConstraint::Exact(value) => {
                    let value = self.expr(value)?;
                    let Some(number) = value.as_int() else {
                        return Ok(ConstraintKind::UnConstrained);
                    };
                    kept.push(IntConstraint::Exact(number.clone()));
                }
                ast::IntConstraint::Range(low, high) => {
                    let low = self.expr(low)?;
                    let high = self.expr(high)?;
                    let (Some(low), Some(high)) = (low.as_int(), high.as_int()) else {
                        return Ok(ConstraintKind::UnConstrained);
                    };
                    kept.push(IntConstraint::Range(Interval::new(
                        low.clone(),
                        high.clone(),
                    )));
                }
            }
        }
        Ok(ConstraintKind::WellConstrained(kept))
    }
}

/// A boolean operator with short-circuiting behavior.
///
/// ASL defines each of these operators as a conditional over its left operand.
#[derive(Debug, Clone, Copy)]
enum ShortCircuit {
    /// `a && b` is `if a then b else FALSE`.
    And,
    /// `a || b` is `if a then TRUE else b`.
    Or,
    /// `a ==> b` is `if a then b else TRUE`.
    Implies,
}

impl ShortCircuit {
    /// How an operator short-circuits, for those that do.
    ///
    /// ASL evaluates the right operand of `&&`, `||` and `==>` only where the
    /// left does not decide the answer. `<=>` evaluates both, as every other
    /// operator does.
    fn of(op: Binop) -> Option<ShortCircuit> {
        Some(match op {
            Binop::Band => ShortCircuit::And,
            Binop::Bor => ShortCircuit::Or,
            Binop::Impl => ShortCircuit::Implies,
            Binop::Add
            | Binop::Sub
            | Binop::Mul
            | Binop::Div
            | Binop::Divrm
            | Binop::Mod
            | Binop::Shl
            | Binop::Shr
            | Binop::Pow
            | Binop::And
            | Binop::Or
            | Binop::Xor
            | Binop::Eq
            | Binop::Ne
            | Binop::Lt
            | Binop::Le
            | Binop::Gt
            | Binop::Ge
            | Binop::Beq => return None,
        })
    }
}

/// The type a conditional binds a name at, given what each arm holds for it.
fn bound_ty(then: Option<&Value>, otherwise: Option<&Value>) -> Result<Option<Ty>> {
    Ok(match (then, otherwise) {
        (Some(then), Some(otherwise)) => Some(typing::join(&then.ty(), &otherwise.ty())?),
        // One arm holds the value the name takes, since the other decides
        // nothing about it.
        (Some(only), None) | (None, Some(only)) => Some(only.ty()),
        (None, None) => None,
    })
}

/// The elements of a tuple value, which must be as many as expected.
fn elements(value: &Value, arity: usize) -> Result<&[Value]> {
    let Some(elements) = value.as_tuple() else {
        unsupported!(
            Construct::UnhandledExpression,
            "a tuple from a call the semantics keep"
        );
    };
    if elements.len() != arity {
        fail!("a tuple of {} for {arity} names", elements.len());
    }
    Ok(elements)
}

/// Extract a range of bits from a value.
fn extract_range(value: &Value, range: BitRange) -> Result<BitValue> {
    match value {
        Value::Bits(bits) => Ok(bits.slice(range)?),
        // Slicing an integer is how the reference expresses truncation.
        Value::Int(number) => {
            // A negative integer takes its two's complement bits, which is what
            // the shift and mask compute. For example, `aslref` gives
            // `(-5)[3:0]` as `'1011'`.
            let mask = (BigInt::ONE << range.width) - 1;
            let taken = (number >> range.offset) & mask;
            let taken = BigUint::try_from(taken).expect("a masked value is never negative");
            Ok(BitValue::literal(taken, range.width)?)
        }
        // A symbolic bitvector would have been `Value::Bits`, so a symbolic
        // value that slices holds an integer.
        Value::Symbolic(expr) if matches!(expr.ty, Ty::Int(_)) => {
            Ok(BitValue::from_expr(Expr::new(
                Ty::Bits(range.width),
                ExprKind::Slice(Slice {
                    value: Box::new(expr.clone()),
                    range,
                }),
            ))?)
        }
        Value::Symbolic(_) | Value::Bool(_) | Value::Label(_) | Value::Tuple(_) => {
            unsupported!(Construct::DynamicSlice, "a slice of {}", value.ty())
        }
    }
}

/// The value an inlined function returned.
fn returned(name: &str, flow: Flow) -> Result<Value> {
    match flow {
        Flow::Return(Some(value)) => Ok(value),
        Flow::Return(None) => fail!("{name} returned no value"),
        Flow::Next => fail!("{name} ended without returning a value"),
    }
}

/// Checks that an inlined procedure returned no value.
fn finished(name: &str, flow: &Flow) -> Result<()> {
    match flow {
        Flow::Next | Flow::Return(None) => Ok(()),
        Flow::Return(Some(_)) => fail!("procedure {name} returned a value"),
    }
}

fn exprs(values: Vec<Value>) -> Result<Vec<Expr>> {
    Ok(values
        .into_iter()
        .map(Value::into_expr)
        .collect::<anyhow::Result<Vec<_>>>()?)
}

/// The names a declaration binds, written as a list for a diagnostic.
fn names_list(item: &ast::LocalDeclItem) -> String {
    item.names()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The noun for an expression's form, intended for diagnostics.
fn expr_noun(expr: &ast::Expr) -> &'static str {
    match &expr.desc {
        ast::ExprDesc::Literal(_) => "literal",
        ast::ExprDesc::Var(_) => "variable",
        ast::ExprDesc::Atc(_, _) => "type conversion",
        ast::ExprDesc::Binop(_, _, _) => "binary operator",
        ast::ExprDesc::Unop(_, _) => "unary operator",
        ast::ExprDesc::Call(_) => "call",
        ast::ExprDesc::Slice(_, _) => "slice",
        ast::ExprDesc::Cond(_, _, _) => "conditional expression",
        ast::ExprDesc::GetArray(_, _) => "array read",
        ast::ExprDesc::GetField(_, _) | ast::ExprDesc::GetFields(_, _) => "record field read",
        ast::ExprDesc::GetCollectionFields(_, _) => "collection field read",
        ast::ExprDesc::GetItem(_, _) => "tuple element",
        ast::ExprDesc::Record(_, _) => "record construction",
        ast::ExprDesc::Tuple(_) => "tuple construction",
        ast::ExprDesc::Array { .. } => "array construction",
        ast::ExprDesc::Arbitrary(_) => "arbitrary value",
        ast::ExprDesc::Pattern(_, _) => "pattern test",
    }
}

/// A value as the semantics would print it, for a diagnostic.
fn describe(value: &Value) -> String {
    match value.clone().into_expr() {
        Ok(expr) => expr.to_string(),
        Err(_) => format!("a value of type {}", value.ty()),
    }
}
