//! Specializing an encoding's pseudocode against the bits the encoding fixes.
//!
//! Walks the function an encoding binds to, computing everything those bits
//! determine and emitting semantics for the rest. A call the boundary table
//! does not name is inlined rather than kept.

// Apply strict enum matching, so that a construct the pseudocode can carry is
// handled or reported rather than falling into a wildcard.
#![deny(clippy::wildcard_enum_match_arm)]

mod builder;
mod locals;

use anyhow::anyhow;
use num_bigint::{BigInt, BigUint};

use asl::ast::{self, GlobalDeclKeyword, SubprogramType};
use asl::program::{Program, Resolution};

use crate::bind::Binding;
use crate::boundary::{Policy, PolicyTable, Primitive};
use crate::eval;
use crate::ir::{
    Assign, Binder, Binop, BitRange, Block, Call, ConstraintKind, Effect, Expr, ExprKind, Field,
    FuncName, GetField, IntConstraint, Interval, LetTuple, Name, Read, Semantics, Slice, Stmt, Ty,
    Unop, Write,
};
use crate::support::{Construct, Unsupported};
use crate::typing;
use crate::value::{BitValue, Label, Value};

use builder::Builder;
use locals::{Local, Locals};

/// How many iterations of one loop specialization will unroll.
///
/// Every counted loop in this architecture is short. A longer one means a bound
/// evaluated to something it should not have.
const UNROLL_LIMIT: u32 = 256;

/// The outcome of specializing one encoding.
///
/// A construct it does not support is an outcome rather than an error, so a
/// caller specializing the whole architecture tells a gap in coverage from a
/// broken pipeline by the variant rather than by the `Result`.
#[derive(Debug)]
pub enum Outcome {
    Semantics(Semantics),
    Unsupported(Unsupported),
}

/// Specialization against one exported program.
#[derive(Debug)]
pub struct Specializer<'a> {
    program: &'a Program,
    policies: PolicyTable,
}

impl<'a> Specializer<'a> {
    /// Specialization against one program.
    ///
    /// Fails where the [boundary table](crate::boundary::PolicyTable) names a
    /// subprogram the program does not declare.
    pub fn new(program: &'a Program) -> anyhow::Result<Specializer<'a>> {
        Ok(Specializer {
            program,
            policies: PolicyTable::checked(program)?,
        })
    }

    /// Build one encoding's semantics by walking the function its binding
    /// names.
    ///
    /// The construct that stopped it is an outcome rather than an error; an
    /// error means a defect, in the export or here.
    pub fn specialize(&self, binding: &Binding) -> anyhow::Result<Outcome> {
        match self.build(binding) {
            Ok(semantics) => Ok(Outcome::Semantics(semantics)),
            Err(Stop::Unsupported(unsupported)) => Ok(Outcome::Unsupported(unsupported)),
            Err(Stop::Failed(err)) => Err(err),
        }
    }

    fn build(&self, binding: &Binding) -> Result<Semantics> {
        let func = self
            .program
            .func(&binding.function)
            .ok_or_else(|| anyhow!("the export declares no function {}", binding.function))?;
        if func.args.len() != binding.args.len() {
            fail!(
                "{} takes {} arguments and the binding supplies {}",
                binding.function,
                func.args.len(),
                binding.args.len()
            );
        }
        let ast::SubprogramBody::Asl(source) = &func.body else {
            unsupported!(Construct::NoBody, "{}", binding.function);
        };

        let params = binding.params();
        let mut specialization = Specialization::new(self, func, binding, &params);
        let flow = specialization
            .stmt(source)
            .map_err(|stop| stop.located_in(&specialization.stack))?;
        let stmts = specialization.builder.finish();
        let body = match flow {
            Flow::Halt => Block::halting(stmts),
            // Nothing follows the top level, so a return yields nothing.
            Flow::Next | Flow::Return(_) => Block::plain(stmts),
        };
        Ok(Semantics {
            encoding: binding.encoding.clone(),
            function: binding.function.clone(),
            params,
            body,
        })
    }
}

/// Why specialization stopped.
///
/// A construct it does not support is a fact about the pseudocode that a
/// coverage report counts. Anything else is a defect, in the input or here.
#[derive(Debug)]
enum Stop {
    Unsupported(Unsupported),
    Failed(anyhow::Error),
}

impl Stop {
    /// Record where an unsupported construct was met, if it does not say yet.
    ///
    /// The innermost subprogram that met one fills this, since its own stack is
    /// the whole chain from the instruction function down. A defect records
    /// nothing, and neither does a construct already located.
    fn located_in(mut self, stack: &[Name]) -> Stop {
        if let Stop::Unsupported(unsupported) = &mut self
            && unsupported.stack.is_empty()
        {
            unsupported.stack = stack.to_vec();
        }
        self
    }
}

impl From<anyhow::Error> for Stop {
    fn from(err: anyhow::Error) -> Stop {
        Stop::Failed(err)
    }
}

type Result<T> = std::result::Result<T, Stop>;

/// Stop on a construct specialization does not support, showing the instance.
macro_rules! unsupported {
    ($construct:expr, $($arg:tt)*) => {
        return ::std::result::Result::Err(Stop::Unsupported(Unsupported::new(
            $construct,
            format!($($arg)*),
        )))
    };
}

/// Stop on a defect, which is not one of the constructs a report counts.
macro_rules! fail {
    ($($arg:tt)*) => {
        return ::std::result::Result::Err(Stop::Failed(::anyhow::anyhow!($($arg)*)))
    };
}

use {fail, unsupported};

/// Where control goes after a statement.
#[derive(Debug)]
enum Flow {
    /// On to the next statement.
    Next,
    /// Out of the subprogram, with whatever it returned.
    Return(Option<Value>),
    /// Nowhere: a call the architecture declares `noreturn` ended the path.
    Halt,
}

/// Which scope a name in the pseudocode belongs to, and what it holds there.
///
/// Locals shadow the program's own declarations, and a name in none of these
/// is a defect rather than a read of machine state.
#[derive(Debug)]
enum Scope<'a> {
    Local(&'a Value),
    /// A local declared without an initialiser.
    Unassigned,
    /// A global constant, with the value the export carries for it.
    Constant(&'a ast::Literal),
    /// A global the export gives no value, which reads as machine state.
    Global,
}

/// A call's name, its evaluated width parameters and its argument values.
struct Invocation {
    name: Name,
    params: Vec<BigInt>,
    args: Vec<Value>,
}

/// One encoding's specialization, as it runs.
struct Specialization<'p> {
    specializer: &'p Specializer<'p>,
    builder: Builder,
    locals: Locals,
    /// The subprograms being specialized, outermost first.
    stack: Vec<Name>,
}

impl<'p> Specialization<'p> {
    /// A specialization with the parameters taken and the arguments bound.
    fn new(
        specializer: &'p Specializer<'p>,
        func: &ast::Func,
        binding: &Binding,
        params: &[Field],
    ) -> Specialization<'p> {
        let mut specialization = Specialization {
            specializer,
            builder: Builder::new(params.iter().map(|field| field.name.clone())),
            locals: Locals::new(),
            stack: vec![binding.function.clone()],
        };
        for (arg, bound) in func.args.iter().zip(&binding.args) {
            specialization
                .locals
                .set(&arg.name, Value::Bits(bound.value.clone()));
        }
        specialization
    }

    /// Returns what a body computes, and the statements it emitted, which are
    /// intercepted rather than added to the block being built.
    fn intercept<T>(
        &mut self,
        body: impl FnOnce(&mut Self) -> Result<T>,
    ) -> Result<(T, Vec<Stmt>)> {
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
                done @ (Flow::Return(_) | Flow::Halt) => Ok(done),
            },
            ast::Stmt::Decl(_, item, ty, initial) => {
                // A declared type is read for the widths it names, which have
                // to evaluate even where a binding takes the value's own type.
                if let Some(ty) = ty {
                    self.ty(ty)?;
                }
                match initial {
                    Some(initial) => self.define(item, initial),
                    None => self.declare(item),
                }
            }
            ast::Stmt::Assign(lexpr, value) => self.assign(lexpr, value),
            ast::Stmt::Call(call) => self.call_statement(call),
            ast::Stmt::Return(None) => Ok(Flow::Return(None)),
            ast::Stmt::Return(Some(value)) => Ok(Flow::Return(Some(self.expr(value)?))),
            ast::Stmt::Cond(cond, then, otherwise) => {
                let guard = self.expr(cond)?;
                match guard.as_bool() {
                    Some(taken) => self.block(if taken { then } else { otherwise }),
                    None => unsupported!(Construct::SurvivingBranch, "{}", describe(&guard)),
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
            // The reference puts this at the end of a linearised case chain,
            // where the architecture says the remaining values cannot occur, so
            // reaching it means one of them did.
            ast::Stmt::Unreachable => fail!("a case the architecture rules out"),
        }
    }

    /// Specializes a block, whose own names go out of scope at its end.
    fn block(&mut self, body: &ast::Stmt) -> Result<Flow> {
        self.locals.enter_block();
        let flow = self.stmt(body);
        self.locals.leave_block();
        flow
    }

    /// Introduce names that hold nothing until something assigns them.
    fn declare(&mut self, item: &ast::LocalDeclItem) -> Result<Flow> {
        for name in item.names() {
            self.locals.declare(name);
        }
        Ok(Flow::Next)
    }

    /// Bind what a declaration's initialiser evaluates to.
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

    /// Bind one source name to a value, naming it where it needs a name.
    ///
    /// The type is the value's own rather than the one the source declared. The
    /// two differ where the source narrowed the value with an `as` conversion,
    /// which is what ASL requires before the narrower type may be claimed.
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

    /// Bind several names from one tuple-valued expression.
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

    /// Bind each name to the element beside it.
    ///
    /// A tuple built element by element is taken apart the same way, so nothing
    /// has to name the tuple itself.
    fn bind_elements(&mut self, names: Vec<Option<Name>>, parts: Vec<Value>) -> Result<()> {
        check_arity(names.len(), parts.len())?;
        for (name, part) in names.into_iter().zip(parts) {
            if let Some(name) = name {
                self.bind(&name, part)?;
            }
        }
        Ok(())
    }

    /// Bind several names from a tuple only an expression describes, which is
    /// what a kept call hands back.
    fn destructure(&mut self, names: Vec<Option<Name>>, value: Value) -> Result<()> {
        let Ty::Tuple(parts) = value.ty() else {
            fail!("a destructuring of {}", value.ty());
        };
        check_arity(names.len(), parts.len())?;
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
            ast::LexprDesc::Discard => Ok(Flow::Next),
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
                self.bind_tuple(names, assigned)?;
                Ok(Flow::Next)
            }
            ast::LexprDesc::SetCollectionFields(state, fields, _) => {
                self.builder.emit(Stmt::Write(Write {
                    state: state.clone(),
                    fields: fields.clone(),
                    value: assigned.into_expr()?,
                }));
                Ok(Flow::Next)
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

    /// Assign to a name, which binds a local and writes machine state.
    ///
    /// A read resolves the name the same way, so the two directions cannot
    /// disagree about which a name is.
    fn assign_var(&mut self, name: &str, value: Value) -> Result<Flow> {
        let writes_state = match self.scope(name)? {
            Scope::Local(_) | Scope::Unassigned => false,
            Scope::Global => true,
            Scope::Constant(_) => fail!("an assignment to the constant {name}"),
        };
        if !writes_state {
            self.bind(name, value)?;
            return Ok(Flow::Next);
        }
        self.builder.emit(Stmt::Write(Write {
            state: name.to_string(),
            fields: Vec::new(),
            value: value.into_expr()?,
        }));
        Ok(Flow::Next)
    }

    /// Write a value into part of a local.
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
        let range = self.bounds(slice)?;
        let Some(value) = assigned.as_bits() else {
            fail!("a write of {} into part of {name}", assigned.ty());
        };
        if value.width() != range.width {
            fail!(
                "{} bits written into a run of {}",
                value.width(),
                range.width
            );
        }
        let Local::Held(current) = self.locals.get(name) else {
            fail!("{name} holds no value to write into");
        };
        let Some(current) = current.as_bits() else {
            fail!("{name} holds {} rather than a bitvector", current.ty());
        };
        let written = current.splice(range.offset, value)?;
        self.locals.set(name, Value::Bits(written));
        Ok(Flow::Next)
    }

    /// An assertion, which the architecture writes to state an invariant.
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

    /// Run a counted loop once per iteration, with its index bound.
    ///
    /// A loop whose bounds the encoding determines is straight-line code the
    /// pseudocode wrote compactly, and unrolling it is what makes the offsets
    /// inside its body literal.
    fn unroll(
        &mut self,
        index: &str,
        start: &ast::Expr,
        dir: ast::ForDirection,
        end: &ast::Expr,
        body: &ast::Stmt,
    ) -> Result<Flow> {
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
        // Both ends are inclusive, and a range that runs backwards is empty
        // rather than an error, which is how the architecture writes a loop
        // over a list that may hold nothing.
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
        let steps: Vec<BigInt> = (0..trips)
            .map(|trip| match dir {
                ast::ForDirection::Up => &first + trip,
                ast::ForDirection::Down => &first - trip,
            })
            .collect();
        // ASL scopes the index to the loop, so it is bound in a scope of the
        // loop's own, and the body takes one of its own on each pass.
        self.locals.enter_block();
        let flow = self.iterate(index, &steps, body);
        self.locals.leave_block();
        flow
    }

    /// Specializes the body once per value the index takes.
    fn iterate(&mut self, index: &str, steps: &[BigInt], body: &ast::Stmt) -> Result<Flow> {
        for step in steps {
            self.locals.set(index, Value::Int(step.clone()));
            match self.block(body)? {
                Flow::Next => {}
                done @ (Flow::Return(_) | Flow::Halt) => return Ok(done),
            }
        }
        Ok(Flow::Next)
    }

    // Calls.

    fn call_statement(&mut self, call: &ast::Call) -> Result<Flow> {
        match call.call_type {
            SubprogramType::Procedure => self.procedure(call),
            // A setter is written as an assignment and desugars to a call whose
            // first argument is the value assigned.
            SubprogramType::Setter => self.setter(call),
            SubprogramType::Function | SubprogramType::Getter => fail!(
                "{} returns a value and was called for its effect",
                call.name
            ),
        }
    }

    /// A call made for its effect.
    fn procedure(&mut self, call: &ast::Call) -> Result<Flow> {
        let invocation = self.invocation(call)?;
        // Every primitive is pure, so calling one for its effect computes
        // nothing and means nothing.
        if let Some(op) = self.primitive(&invocation.name)? {
            fail!("the primitive {} was called for its effect", op.name());
        }
        let effect = self.effect(&invocation.name);
        let call = Call {
            callee: self.callee(&invocation.name)?,
            effect,
            params: invocation.params,
            args: exprs(invocation.args)?,
        };
        self.builder.emit(Stmt::Call(call));
        Ok(match effect {
            Effect::NoReturn => Flow::Halt,
            Effect::Pure | Effect::ReadOnly | Effect::Unrestricted => Flow::Next,
        })
    }

    /// A write through an accessor, which the source writes as an assignment.
    fn setter(&mut self, call: &ast::Call) -> Result<Flow> {
        let mut invocation = self.invocation(call)?;
        if invocation.args.is_empty() {
            fail!(
                "the setter {} was called with no value to write",
                invocation.name
            );
        }
        // The reference desugars a setter to take the assigned value as its
        // first argument, ahead of the accessor's own.
        let value = invocation.args.remove(0);
        self.builder.emit(Stmt::Assign(Assign {
            callee: self.callee(&invocation.name)?,
            params: invocation.params,
            args: exprs(invocation.args)?,
            value: value.into_expr()?,
        }));
        Ok(Flow::Next)
    }

    /// A call in expression position, at the type the callee returns.
    fn call_expr(&mut self, call: &ast::Call, node: &ast::Expr) -> Result<Value> {
        let invocation = self.invocation(call)?;
        if let Some(op) = self.primitive(&invocation.name)?
            && let Some(value) = eval::primitive(op, &invocation.params, &invocation.args)?
        {
            return Ok(value);
        }
        let ty = self.ty_of(node)?;
        let call = Call {
            callee: self.callee(&invocation.name)?,
            effect: self.effect(&invocation.name),
            params: invocation.params,
            args: exprs(invocation.args)?,
        };
        Ok(Value::from_expr(Expr::call(ty, call))?)
    }

    /// The name, width parameters and argument values of a call.
    fn invocation(&mut self, call: &ast::Call) -> Result<Invocation> {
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

    /// The primitive a call names, where the boundary table says it is one.
    fn primitive(&self, name: &str) -> Result<Option<Primitive>> {
        Ok(
            match self.specializer.policies.policy(self.source_name(name)?) {
                Policy::Primitive(op) => Some(op),
                Policy::Boundary | Policy::Inline => None,
            },
        )
    }

    /// The name a kept call goes by, and which overload it resolved to.
    fn callee(&self, name: &str) -> Result<FuncName> {
        Ok(FuncName::from_resolution(self.resolve(name)?))
    }

    /// The name the source wrote for a declared name.
    fn source_name(&self, name: &str) -> Result<&Name> {
        Ok(self.resolve(name)?.name())
    }

    fn resolve(&self, name: &str) -> Result<&Resolution> {
        match self.specializer.program.resolve(name) {
            Some(resolution) => Ok(resolution),
            None => fail!("the export declares no subprogram {name}"),
        }
    }

    /// What the architecture says a subprogram may do.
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
            ast::ExprDesc::Atc(inner, _) => self.type_assertion(inner, expr),
            ast::ExprDesc::Binop(op, left, right) => self.binary(*op, left, right, expr),
            ast::ExprDesc::Unop(op, inner) => self.unary(*op, inner, expr),
            ast::ExprDesc::Call(call) => self.call_expr(call, expr),
            ast::ExprDesc::Slice(base, slices) => self.slice(base, slices),
            ast::ExprDesc::Cond(cond, then, otherwise) => {
                let guard = self.expr(cond)?;
                match guard.as_bool() {
                    Some(taken) => self.expr(if taken { then } else { otherwise }),
                    None => unsupported!(Construct::SurvivingBranch, "{}", describe(&guard)),
                }
            }
            ast::ExprDesc::GetField(base, field) => self.get_field(base, field, expr),
            ast::ExprDesc::GetFields(base, fields) => self.get_fields(base, fields, expr),
            ast::ExprDesc::GetCollectionFields(state, fields) => {
                let ty = self.ty_of(expr)?;
                Ok(Value::from_expr(Expr::new(
                    ty,
                    ExprKind::Read(Read {
                        state: state.clone(),
                        fields: fields.clone(),
                    }),
                ))?)
            }
            ast::ExprDesc::GetItem(base, index) => self.item(base, *index),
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

    /// A value at a type the source narrowed it to.
    ///
    /// The conversion is a check rather than a computation, so a value the
    /// encoding determined needs nothing: type checking has already agreed it
    /// fits.
    ///
    /// The type comes from the node rather than from the conversion, since the
    /// two differ where the source wrote a type name: the node keeps the name
    /// and the conversion carries the structure it stands for.
    fn type_assertion(&mut self, inner: &ast::Expr, node: &ast::Expr) -> Result<Value> {
        let value = self.expr(inner)?;
        let ty = self.ty_of(node)?;
        if value.is_known() || value.ty() == ty {
            return Ok(value);
        }
        unsupported!(Construct::UnhandledExpression, "a narrowing to {ty}")
    }

    fn literal(&mut self, literal: &ast::Literal, node: &ast::Expr) -> Result<Value> {
        Ok(match literal {
            ast::Literal::Int(number) => Value::Int(number.clone()),
            ast::Literal::Bool(flag) => Value::Bool(*flag),
            ast::Literal::BitVector(bits) => {
                let text = bits.bits();
                let width = u32::try_from(text.len()).expect("a literal fits a word count");
                // A zero-width literal is legal ASL and parses as nothing.
                let value = if text.is_empty() {
                    BigUint::ZERO
                } else {
                    BigUint::parse_bytes(text.as_bytes(), 2)
                        .ok_or_else(|| anyhow!("the literal '{text}' is not binary"))?
                };
                Value::Bits(BitValue::literal(value, width)?)
            }
            ast::Literal::String(text) => {
                Value::Symbolic(Expr::new(Ty::Str, ExprKind::Str(text.clone())))
            }
            ast::Literal::Label(name) => Value::Label(self.label(name, node)?),
            ast::Literal::Real(_) => unsupported!(Construct::UnhandledType, "a real literal"),
        })
    }

    /// A label, with the enumeration it belongs to taken from its type.
    fn label(&mut self, name: &str, node: &ast::Expr) -> Result<Label> {
        let Some(ast::Ty::Named(enumeration)) = node.ty.as_ref() else {
            unsupported!(Construct::UnhandledType, "the label {name} has no type");
        };
        Ok(Label {
            name: name.to_string(),
            enumeration: enumeration.clone(),
        })
    }

    /// A name: a local, a constant with a value, or a read of machine state.
    fn variable(&mut self, name: &str, node: &ast::Expr) -> Result<Value> {
        let constant = match self.scope(name)? {
            Scope::Local(value) => return Ok(value.clone()),
            // The reference materializes a value of the declared type for a
            // local nothing has assigned. Reading one is that shape.
            Scope::Unassigned => {
                unsupported!(Construct::BaseValue, "{name} is read unassigned")
            }
            Scope::Constant(literal) => Some(literal.clone()),
            Scope::Global => None,
        };
        if let Some(literal) = constant {
            return self.literal(&literal, node);
        }
        let ty = self.ty_of(node)?;
        Ok(Value::from_expr(Expr::new(
            ty,
            ExprKind::Read(Read {
                state: name.to_string(),
                fields: Vec::new(),
            }),
        ))?)
    }

    /// Which scope a name belongs to, with locals shadowing the program's own.
    fn scope(&self, name: &str) -> Result<Scope<'_>> {
        match self.locals.get(name) {
            Local::Held(value) => return Ok(Scope::Local(value)),
            Local::Unassigned => return Ok(Scope::Unassigned),
            Local::Absent => {}
        }
        if let Some(literal) = self.specializer.program.constant(name) {
            return Ok(Scope::Constant(literal));
        }
        match self.specializer.program.global(name) {
            Some(GlobalDeclKeyword::Var | GlobalDeclKeyword::Config | GlobalDeclKeyword::Let) => {
                Ok(Scope::Global)
            }
            // A constant the export gives no value would otherwise be read as
            // machine state, which is a different thing entirely.
            Some(GlobalDeclKeyword::Constant) => {
                fail!("the export gives the constant {name} no value")
            }
            None => fail!("{name} names nothing the program declares"),
        }
    }

    fn binary(
        &mut self,
        op: ast::Binop,
        left: &ast::Expr,
        right: &ast::Expr,
        node: &ast::Expr,
    ) -> Result<Value> {
        // Concatenation joins segments rather than applying an operator, so a
        // run of known bits beside an open field stays one value.
        if op == ast::Binop::BvConcat {
            let left = self.bits(left)?;
            let right = self.bits(right)?;
            return Ok(Value::Bits(BitValue::join([left, right])));
        }
        let op = Binop::from_asl(op).map_err(|err| {
            Stop::Unsupported(Unsupported::new(
                Construct::UnhandledOperator,
                format!("{err:#}"),
            ))
        })?;
        if let Some(value) = self.lazy(op, left, right)? {
            return Ok(value);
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

    /// A boolean operator whose right operand ASL evaluates only where the left
    /// does not determine the answer.
    ///
    /// `a && b` means `if a then b else FALSE` and `a || b` means `if a then
    /// TRUE else b`, so whatever the right operand emits is emitted under the
    /// condition the source guards it with. Yields nothing for an operator that
    /// evaluates both operands.
    fn lazy(&mut self, op: Binop, left: &ast::Expr, right: &ast::Expr) -> Result<Option<Value>> {
        let Some(shortcut) = shortcut(op) else {
            return Ok(None);
        };
        let guard = self.expr(left)?;
        match guard.as_bool() {
            Some(known) if known == shortcut.settles => {
                return Ok(Some(Value::Bool(shortcut.result)));
            }
            // The left operand determined nothing, so the result is the right
            // one, evaluated where it stands.
            Some(_) => return Ok(Some(self.expr(right)?)),
            None => {}
        }

        // An operand that emits nothing evaluates the same either way, so the
        // operator is the form the semantics take for it. One that emits would
        // have to be guarded by the condition the source wrote.
        let (value, guarded) = self.intercept(|this| this.expr(right))?;
        if !guarded.is_empty() {
            unsupported!(
                Construct::SurvivingBranch,
                "a guarded operand of {} statements",
                guarded.len()
            );
        }
        let expr = Expr::binop(Ty::Bool, op, guard.into_expr()?, value.into_expr()?);
        Ok(Some(Value::from_expr(expr)?))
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

    /// Evaluate an expression that has to be a bitvector.
    fn bits(&mut self, expr: &ast::Expr) -> Result<BitValue> {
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
            let range = self.bounds(slice)?;
            parts.push(extract(&value, range)?);
        }
        Ok(Value::Bits(BitValue::join(parts)))
    }

    /// The run a slice takes, whose offset and width are both literal.
    fn bounds(&mut self, slice: &ast::Slice) -> Result<BitRange> {
        let (offset, width) = match slice {
            ast::Slice::Single(index) => (self.number(index)?, BigInt::ONE),
            ast::Slice::Range(high, low) => {
                let high = self.number(high)?;
                let low = self.number(low)?;
                (low.clone(), high - low + 1)
            }
            ast::Slice::Length(offset, length) => (self.number(offset)?, self.number(length)?),
            ast::Slice::Star(factor, length) => {
                let factor = self.number(factor)?;
                let length = self.number(length)?;
                (factor * &length, length)
            }
        };
        let (Ok(offset), Ok(width)) = (u32::try_from(&offset), u32::try_from(&width)) else {
            unsupported!(Construct::DynamicSlice, "a run of {width} bits at {offset}");
        };
        Ok(BitRange::new(offset, width))
    }

    /// An expression the encoding has to determine, as a number.
    fn number(&mut self, what: &ast::Expr) -> Result<BigInt> {
        let value = self.expr(what)?;
        match value.as_int() {
            Some(number) => Ok(number.clone()),
            None => unsupported!(Construct::DynamicSlice, "{}", describe(&value)),
        }
    }

    /// A field of a record that is carried but never built.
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

    /// Several named runs of a bitvector, joined most significant first.
    fn get_fields(
        &mut self,
        base: &ast::Expr,
        fields: &[ast::Identifier],
        node: &ast::Expr,
    ) -> Result<Value> {
        // A read of several fields of machine state is one read naming them.
        if let ast::ExprDesc::Var(state) = &base.desc {
            let reads_state = matches!(self.scope(state)?, Scope::Global);
            if reads_state {
                let ty = self.ty_of(node)?;
                return Ok(Value::from_expr(Expr::new(
                    ty,
                    ExprKind::Read(Read {
                        state: state.clone(),
                        fields: fields.to_vec(),
                    }),
                ))?);
            }
        }
        unsupported!(
            Construct::RecordValue,
            "a read of {} record fields",
            fields.len()
        )
    }

    /// One element of a tuple specialization built.
    fn item(&mut self, base: &ast::Expr, index: usize) -> Result<Value> {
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

    /// A pattern test, desugared into the operators the semantics have.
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

    /// One alternative of a pattern, as a boolean.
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

    /// A mask test, which compares the bits the mask cares about.
    fn masked(&mut self, subject: &Value, mask: &ast::Mask) -> Result<Value> {
        let Some(bits) = subject.as_bits() else {
            unsupported!(
                Construct::UnhandledExpression,
                "a mask over {}",
                subject.ty()
            );
        };
        let pattern = mask.pattern();
        let width = u32::try_from(pattern.len()).expect("a mask fits a word count");
        if width != bits.width() {
            return Ok(Value::Bool(false));
        }
        let care = to_number(pattern, |bit| bit != 'x');
        let wanted = to_number(pattern, |bit| bit == '1');
        if care == BigUint::ZERO {
            return Ok(Value::Bool(true));
        }
        let care = Value::bits(care, width)?;
        let masked = eval::binop(Ty::Bits(width), Binop::And, subject.clone(), care)?;
        self.compare(Binop::Eq, masked, Value::bits(wanted, width)?)
    }

    fn compare(&mut self, op: Binop, left: Value, right: Value) -> Result<Value> {
        Ok(eval::binop(Ty::Bool, op, left, right)?)
    }

    // Types.

    /// The type the reference inferred for a node.
    fn ty_of(&mut self, node: &ast::Expr) -> Result<Ty> {
        let Some(ty) = node.ty.as_ref() else {
            fail!("a {} carries no inferred type", kind(node));
        };
        let ty = ty.clone();
        self.ty(&ty)
    }

    /// Convert one of the reference's types, evaluating the widths it names.
    fn ty(&mut self, ty: &ast::Ty) -> Result<Ty> {
        Ok(match ty {
            ast::Ty::Bits(width, _) => {
                let value = self.expr(width)?;
                let Some(number) = value.as_int().and_then(|number| u32::try_from(number).ok())
                else {
                    unsupported!(Construct::DynamicWidth, "{}", describe(&value));
                };
                Ty::Bits(number)
            }
            ast::Ty::Int(constraint) => Ty::Int(self.constraint(constraint)?),
            ast::Ty::Bool => Ty::Bool,
            ast::Ty::String => Ty::Str,
            ast::Ty::Tuple(parts) => Ty::Tuple(
                parts
                    .iter()
                    .map(|part| self.ty(part))
                    .collect::<Result<Vec<_>>>()?,
            ),
            // Resolve named types into underlying bit-vector types, when
            // possible.
            ast::Ty::Named(name) => match self.specializer.program.named_type(name) {
                Some(ast::Ty::Bits(width, _)) => {
                    let width = width.clone();
                    self.ty(&ast::Ty::Bits(width, Vec::new()))?
                }
                _ => Ty::Named(name.clone()),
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

/// The left operand's value that short-circuits an operator, and the answer it
/// gives.
///
/// The two differ for implication: `FALSE ==> b` is TRUE, where `FALSE && b` is
/// FALSE and `TRUE || b` is TRUE.
struct Shortcut {
    settles: bool,
    result: bool,
}

/// How an operator short-circuits, for the three that do.
///
/// ASL evaluates the right operand of `&&`, `||` and `==>` only where the left
/// does not determine the answer. `<=>` evaluates both, as every other operator
/// does.
fn shortcut(op: Binop) -> Option<Shortcut> {
    let (settles, result) = match op {
        Binop::Band => (false, false),
        Binop::Bor => (true, true),
        Binop::Impl => (false, true),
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
    };
    Some(Shortcut { settles, result })
}

/// One run out of a value, however the value is held.
fn extract(value: &Value, range: BitRange) -> Result<BitValue> {
    if let Some(bits) = value.as_bits() {
        return Ok(bits.slice(range)?);
    }
    // Slicing an integer is how the reference writes a truncation.
    if let Some(number) = value.as_int() {
        let mask = (BigInt::ONE << range.width) - 1;
        let taken = (number >> range.offset) & mask;
        let Ok(taken) = BigUint::try_from(taken) else {
            fail!("a slice of the negative value {number}");
        };
        return Ok(BitValue::literal(taken, range.width)?);
    }
    let Value::Symbolic(expr) = value else {
        unsupported!(Construct::DynamicSlice, "a slice of {}", value.ty());
    };
    if !matches!(expr.ty, Ty::Int(_)) {
        unsupported!(Construct::DynamicSlice, "a slice of {}", expr.ty);
    }
    Ok(BitValue::from_expr(Expr::new(
        Ty::Bits(range.width),
        ExprKind::Slice(Slice {
            value: Box::new(expr.clone()),
            range,
        }),
    ))?)
}

/// Check that a destructuring binds one name per element.
fn check_arity(names: usize, elements: usize) -> Result<()> {
    if names != elements {
        fail!("{names} names bound from {elements} elements");
    }
    Ok(())
}

/// Values as the expressions they denote.
fn exprs(values: Vec<Value>) -> Result<Vec<Expr>> {
    Ok(values
        .into_iter()
        .map(Value::into_expr)
        .collect::<anyhow::Result<Vec<_>>>()?)
}

/// The kind of an expression, for a message that has to name one.
fn kind(expr: &ast::Expr) -> &'static str {
    match &expr.desc {
        ast::ExprDesc::Literal(_) => "literal",
        ast::ExprDesc::Var(_) => "variable",
        ast::ExprDesc::Atc(_, _) => "type assertion",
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

/// The bits of a mask a predicate selects, as a number.
fn to_number(pattern: &str, wanted: impl Fn(char) -> bool) -> BigUint {
    let mut value = BigUint::ZERO;
    for bit in pattern.chars() {
        value <<= 1;
        if wanted(bit) {
            value |= BigUint::ONE;
        }
    }
    value
}
