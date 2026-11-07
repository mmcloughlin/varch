//! Lowering an encoding's semantics to a Verus specification.

// Apply strict enum matching, so every semantics node must be emitted.
#![deny(clippy::wildcard_enum_match_arm)]

pub mod library;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::PathBuf;

use anyhow::{Context as _, bail};
use asl::program::Program;
use heck::ToSnakeCase as _;
use itertools::Itertools as _;
use num_bigint::BigInt;
use strum::IntoStaticStr;

use crate::analysis;
use crate::ir;
use crate::verus::{
    BinOp, Block, Else, Expr, ExprStruct, FieldValue, File, FnArg, Item, ItemEnum, ItemFn, Local,
    Pat, Path, PathSegment, Type, UnOp,
};
use library::{Integer, Library, Modelled, NATIVE_WIDTH, Target};

/// The variable name the machine state is threaded under.
const STATE_NAME: &str = library::MACHINE_FIELD;

/// A construct the emitter does not support.
#[derive(Debug, Clone, PartialEq, Eq, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Unsupported {
    /// A subprogram the library does not define.
    Callee(ir::Name),
    /// A state element the machine does not model.
    State(ir::Name),
    /// A bitwise operation above the native width.
    Width(u32),
    /// An operator the library does not define.
    Operator(ir::Binop),
    /// A field of a record.
    RecordField(ir::Name),
    /// A string, which only ever names a diagnostic or a machine's choice.
    Str,
    /// Several names bound from one value.
    TupleBinding,
    /// A condition the architecture asserts.
    Assertion,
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
            Unsupported::Str | Unsupported::TupleBinding | Unsupported::Assertion => Ok(()),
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

/// The value a block takes once its statements are done.
#[derive(Debug)]
enum Tail {
    /// The machine and how execution ended, which is the specification's
    /// result.
    Execution,
    /// One value per name a conditional binds, the machine first where an arm
    /// writes it.
    Bound(Vec<Expr>),
    /// Nothing, since the block halts before its end.
    Halts,
}

impl Tail {
    fn value(&self) -> Result<Expr> {
        match self {
            Tail::Execution => Ok(execution(library::Outcome::Retired)),
            Tail::Bound(values) => match values.as_slice() {
                [] => fail!("a conditional binds nothing for its arms to yield"),
                [value] => Ok(value.clone()),
                values => Ok(Expr::Tuple(values.to_vec())),
            },
            Tail::Halts => fail!("a block that halts reached its end"),
        }
    }
}

/// What a statement emits as.
#[derive(Debug)]
enum Emitted {
    /// A binding, after which the rest of the block follows.
    Binding(Local),
    /// The block's value, after which nothing follows.
    Value(Expr),
}

/// Whether a conditional's arms yield the machine as well as what it binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Joins {
    Machine,
    NamesOnly,
}

/// The result of emitting a set of encodings.
#[derive(Debug)]
pub struct Specifications {
    encodings: BTreeMap<ir::Name, File>,
    unsupported: BTreeMap<ir::Name, Unsupported>,
    declarations: File,
    index: File,
}

impl Specifications {
    /// The module holding one specification per encoding.
    const ENCODINGS_MODULE: &str = "encodings";

    /// The module declaring the types the specifications name.
    const DECLARATIONS_MODULE: &str = "declarations";

    /// The tree emitted from a set of encodings.
    fn new(
        encodings: BTreeMap<ir::Name, File>,
        unsupported: BTreeMap<ir::Name, Unsupported>,
        declarations: File,
    ) -> Specifications {
        let index = File {
            doc: vec!["Specifications of AArch64 encodings.".to_string()],
            mods: encodings
                .keys()
                .map(|encoding| Self::module_name(encoding))
                .collect(),
            uses: Vec::new(),
            items: Vec::new(),
        };
        Specifications {
            encodings,
            unsupported,
            declarations,
            index,
        }
    }

    /// The specification each encoding emitted as.
    pub fn encodings(&self) -> &BTreeMap<ir::Name, File> {
        &self.encodings
    }

    /// The construct that stopped each encoding that emitted none.
    pub fn unsupported(&self) -> &BTreeMap<ir::Name, Unsupported> {
        &self.unsupported
    }

    /// The declarations referenced by the encoding specifications.
    pub fn declarations(&self) -> &File {
        &self.declarations
    }

    /// A module declaration for each specification.
    pub fn index(&self) -> &File {
        &self.index
    }

    /// Every file of the generated tree.
    pub fn sources(&self) -> Vec<Source> {
        let mut sources = vec![
            Source::generated(Self::DECLARATIONS_MODULE, &self.declarations),
            Source::generated(Self::ENCODINGS_MODULE, &self.index),
        ];
        for (encoding, file) in &self.encodings {
            let module = PathBuf::from(Self::ENCODINGS_MODULE).join(Self::module_name(encoding));
            sources.push(Source::generated(module, file));
        }
        sources
    }

    /// The module an encoding's specification is written under.
    fn module_name(encoding: &str) -> String {
        encoding.to_snake_case()
    }
}

/// One file of the generated tree.
#[derive(Debug)]
pub struct Source {
    /// Where the file goes, relative to the directory the tree is rooted at.
    pub path: PathBuf,
    /// The text to write there.
    pub text: String,
}

impl Source {
    /// A file of the tree, headed by the notice that it is generated.
    fn generated(module: impl Into<PathBuf>, file: &File) -> Source {
        Source {
            path: module.into().with_extension("rs"),
            text: format!(
                "// Code @generated by `{}`. DO NOT EDIT.\n\n{file}",
                env!("CARGO_PKG_NAME")
            ),
        }
    }
}

/// Declarations for the types the semantics depend on.
fn declarations<'a>(
    program: &Program,
    semantics: impl IntoIterator<Item = &'a ir::Semantics>,
) -> anyhow::Result<File> {
    let mut named = BTreeSet::new();
    for one in semantics {
        named.extend(analysis::types_named(one));
    }
    let mut items = Vec::new();
    for name in named {
        // Every name here is an enumeration: a label belongs to one by
        // construction, and an encoding's fields are bitvectors.
        let Some(labels) = program.enum_labels(name) else {
            bail!("the semantics name {name}, which declares no enumeration");
        };
        items.push(Item::Enum(ItemEnum {
            doc: vec![format!("The architecture's `{name}`.")],
            ident: library::type_name(name),
            variants: labels
                .iter()
                .map(|label| library::label_name(name, label))
                .collect(),
        }));
    }
    Ok(File {
        doc: Vec::new(),
        mods: Vec::new(),
        uses: Vec::new(),
        items,
    })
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

    /// Emit encoding semantics as Verus specification files.
    ///
    /// An encoding the emitter does not support is not included, and is
    /// recorded under `unsupported` instead, so an unsupported construct is
    /// never what this fails on.
    pub fn architecture<'s>(
        &self,
        program: &Program,
        semantics: impl IntoIterator<Item = &'s ir::Semantics>,
    ) -> anyhow::Result<Specifications> {
        let mut encodings = BTreeMap::new();
        let mut unsupported = BTreeMap::new();
        let mut emitted = Vec::new();
        for one in semantics {
            let name = &one.encoding;
            if encodings.contains_key(name) || unsupported.contains_key(name) {
                bail!("{name} appears twice among the semantics");
            }
            match self.file(one) {
                Ok(file) => {
                    emitted.push(one);
                    encodings.insert(name.clone(), file);
                }
                Err(Error::Unsupported(construct)) => {
                    unsupported.insert(name.clone(), construct);
                }
                Err(Error::Failed(err)) => return Err(err),
            }
        }
        Ok(Specifications::new(
            encodings,
            unsupported,
            declarations(program, emitted)?,
        ))
    }

    /// Emit an encoding's semantics as a file of Verus source.
    pub fn file(&self, semantics: &ir::Semantics) -> Result<File> {
        Ok(File {
            doc: Vec::new(),
            mods: Vec::new(),
            uses: library::specification_imports(),
            items: vec![Item::Fn(self.specification(semantics)?)],
        })
    }

    /// An encoding's semantics as a specification function, taking the machine
    /// state and the encoding's free fields.
    fn specification(&self, semantics: &ir::Semantics) -> Result<ItemFn> {
        // Confirm nothing the encoding binds is the machine's own name.
        //
        // The name is the emitter's choice, so a collision is a defect in that
        // choice rather than a construct the library could define.
        if analysis::names_bound(semantics).contains(STATE_NAME) {
            fail!("the encoding binds {STATE_NAME}, which the machine is threaded under");
        }

        // Take the machine, then the encoding's free fields.
        let mut inputs = vec![FnArg {
            ident: STATE_NAME.to_string(),
            ty: Type::Path(library::machine_path()),
        }];
        for param in &semantics.params {
            inputs.push(FnArg {
                ident: param.name.clone(),
                ty: type_of(&param.ty)?,
            });
        }

        // Assemble the function around the folded body.
        Ok(ItemFn {
            doc: vec![format!(
                "`{}`, specialized from `{}`.",
                semantics.encoding, semantics.function
            )],
            ident: semantics.encoding.clone(),
            inputs,
            output: Type::Path(library::execution_path()),
            body: self.block(&semantics.body.stmts, &Tail::Execution)?,
        })
    }

    /// Fold a statement list into a block ending at the value the tail names.
    fn block(&self, stmts: &[ir::Stmt], tail: &Tail) -> Result<Block> {
        let mut locals = Vec::new();
        let mut stmts = stmts;
        while let Some((first, rest)) = stmts.split_first() {
            match self.statement(first, rest, tail)? {
                Emitted::Binding(local) => locals.push(local),
                Emitted::Value(value) => return Ok(Block::new(locals, value)),
            }
            stmts = rest;
        }
        Ok(Block::new(locals, tail.value()?))
    }

    /// One statement, and what it emits as given the rest of its block.
    fn statement(&self, stmt: &ir::Stmt, rest: &[ir::Stmt], tail: &Tail) -> Result<Emitted> {
        Ok(match stmt {
            ir::Stmt::Let(node) => {
                let value = self.bound_value(&node.value, &node.ty)?;
                Emitted::Binding(Local::bind(node.name.clone(), value))
            }
            ir::Stmt::Assign(node) => Emitted::Binding(self.assign(node)?),
            ir::Stmt::Write(node) => Emitted::Binding(self.write(node)?),
            ir::Stmt::If(node) => self.conditional(node, rest, tail)?,
            ir::Stmt::Call(node) => ends_block(retired(node)?, rest)?,
            ir::Stmt::Unreachable => {
                let unreachable = Expr::call(Path::plain(library::UNREACHABLE), Vec::new());
                ends_block(unreachable, rest)?
            }
            ir::Stmt::Undefined => ends_block(execution(library::Outcome::Undefined), rest)?,
            ir::Stmt::LetTuple(_) => unsupported!(Unsupported::TupleBinding),
            ir::Stmt::Assert(_) => unsupported!(Unsupported::Assertion),
        })
    }

    /// A conditional, which either binds what its arms yield or is the value
    /// of the block it is in.
    fn conditional(&self, node: &ir::If, rest: &[ir::Stmt], tail: &Tail) -> Result<Emitted> {
        let cond = self.expr(&node.cond)?;

        // An arm that ends the specification on some path makes the conditional
        // the block's value, and what follows moves into each arm that falls
        // through.
        if ends_on_some_path(&node.then) || ends_on_some_path(&node.otherwise) {
            let then = self.continued_arm(&node.then, node, rest, tail)?;
            let otherwise = self.continued_arm(&node.otherwise, node, rest, tail)?;
            let value = Expr::conditional(cond, then, else_branch(otherwise));
            return Ok(Emitted::Value(value));
        }

        // Otherwise both arms yield, and the machine is one of the values
        // where an arm writes it or where nothing else is bound.
        let writes = analysis::writes_state(&node.then) || analysis::writes_state(&node.otherwise);
        let joins = if node.binds.is_empty() || writes {
            Joins::Machine
        } else {
            Joins::NamesOnly
        };
        Ok(Emitted::Binding(Local {
            pat: bound_pattern(node, joins),
            value: Expr::conditional(
                cond,
                self.binding_arm(&node.then, &node.binds, joins)?,
                else_branch(self.binding_arm(&node.otherwise, &node.binds, joins)?),
            ),
        }))
    }

    /// One arm of a conditional that is the block's value.
    ///
    /// Where the arm falls through rather than halting, what followed the
    /// conditional moves inside it.
    fn continued_arm(
        &self,
        arm: &ir::Block,
        node: &ir::If,
        rest: &[ir::Stmt],
        tail: &Tail,
    ) -> Result<Block> {
        // An arm yields no values where it halts, and nothing follows it.
        let Some(values) = arm.values() else {
            return self.block(&arm.stmts, &Tail::Halts);
        };
        // What the arm yields binds the conditional's names, and what followed
        // the conditional runs after them.
        let mut continued = arm.stmts.clone();
        for (bind, value) in node.binds.iter().zip_eq(values) {
            continued.push(ir::Stmt::Let(ir::Let {
                name: bind.name.clone(),
                ty: bind.ty.clone(),
                value: value.clone(),
            }));
        }
        continued.extend(rest.iter().cloned());
        self.block(&continued, tail)
    }

    /// One arm of a conditional that binds, yielding one value for each name.
    fn binding_arm(&self, block: &ir::Block, binds: &[ir::Field], joins: Joins) -> Result<Block> {
        let tail = match block.values() {
            Some(values) => {
                let mut yielded = match joins {
                    Joins::Machine => vec![Expr::path(STATE_NAME)],
                    Joins::NamesOnly => Vec::new(),
                };
                for (bind, value) in binds.iter().zip_eq(values) {
                    yielded.push(self.bound_value(value, &bind.ty)?);
                }
                Tail::Bound(yielded)
            }
            None => Tail::Halts,
        };
        self.block(&block.stmts, &tail)
    }

    /// A write through an accessor.
    fn assign(&self, assign: &ir::Assign) -> Result<Local> {
        let name = assign.callee.name();
        let Some(target) = self.library.setter(name) else {
            unsupported!(Unsupported::Callee(name.clone()));
        };
        let args = self.arguments(assign.accessor_args())?;
        // Rust infers the write's const generic widths from its value.
        let widths = Vec::new();
        Ok(Local::bind(
            STATE_NAME,
            Expr::method(Expr::path(STATE_NAME), target.name(), widths, args),
        ))
    }

    /// A write of machine state.
    fn write(&self, write: &ir::Write) -> Result<Local> {
        let value = self.expr(&write.value)?;
        let written = match (&write.access, self.library.modelled(&write.state)) {
            // A global modelled whole takes the value as it is.
            (ir::Access::Whole, Some(Modelled::Whole)) => value,
            // A collection's fields each take their own run of it.
            (ir::Access::Fields(names), Some(Modelled::Fields(fields))) => {
                let accessed = accessed_fields(&write.state, fields, names)?;
                collection(&write.state, fields, &accessed, &value)
            }
            // Anything else accesses state the machine does not model.
            (ir::Access::Whole, Some(Modelled::Fields(_)) | None)
            | (ir::Access::Fields(_), Some(Modelled::Whole) | None) => {
                unsupported!(Unsupported::State(write.state.clone()))
            }
        };
        let updated = FieldValue::new(library::global_name(&write.state), written);
        Ok(Local::bind(STATE_NAME, machine_updating(updated)))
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
            ir::ExprKind::Bit(bit) => self.bit(bit),
            ir::ExprKind::Concat(parts) => self.concat(parts),
            ir::ExprKind::Read(read) => self.read(read),
            ir::ExprKind::Arbitrary => Ok(Expr::Arbitrary(type_of(&expr.ty)?)),
            ir::ExprKind::GetField(field) => {
                unsupported!(Unsupported::RecordField(field.field.clone()))
            }
            ir::ExprKind::Str(_) => unsupported!(Unsupported::Str),
        }
    }

    /// One expression, emitted at the integer type its position takes.
    fn integer_expr(&self, expr: &ir::Expr, ty: Integer) -> Result<Expr> {
        let value = self.expr(expr)?;
        // A literal takes the type of its position rather than carrying one.
        if matches!(expr.kind, ir::ExprKind::Int(_)) {
            return Ok(value);
        }
        Ok(coerced(value, integer_expr_type(expr)?, ty))
    }

    /// The value a name is bound to.
    ///
    /// An integer expression in Verus may be inferred to have a different type
    /// than the declared type. In that case the expression is explicitly cast
    /// to the declared type.
    fn bound_value(&self, value: &ir::Expr, ty: &ir::Ty) -> Result<Expr> {
        match Integer::of(ty) {
            Some(integer) => self.integer_expr(value, integer),
            None => self.expr(value),
        }
    }

    fn unop(&self, node: &ir::Unary) -> Result<Expr> {
        let operand = self.expr(&node.operand)?;
        Ok(match node.op {
            ir::Unop::Bnot => Expr::unary(UnOp::Not, operand),
            ir::Unop::Neg => Expr::unary(UnOp::Neg, operand),
            // Rust's `!` is boolean here, so bitwise inversion is a method.
            ir::Unop::Not => Expr::method(operand, library::BITS_NOT, [], Vec::new()),
        })
    }

    fn binop(&self, node: &ir::Binary, ty: &ir::Ty) -> Result<Expr> {
        match node.op {
            ir::Binop::Add => self.additive(node, BinOp::Add, library::BITS_ADD),
            ir::Binop::Sub => self.additive(node, BinOp::Sub, library::BITS_SUB),
            ir::Binop::Mul => self.binary_operator(node, BinOp::Mul),
            ir::Binop::And => self.bitwise(node, library::BITS_AND),
            ir::Binop::Or => self.bitwise(node, library::BITS_OR),
            ir::Binop::Xor => self.bitwise(node, library::BITS_XOR),
            ir::Binop::Divrm => self.integer_call(library::INT_DIVRM, node, Integer::Int, ty),
            ir::Binop::Mod => self.integer_call(library::INT_MODULO, node, Integer::Int, ty),
            ir::Binop::Shl => self.integer_call(library::INT_SHL, node, Integer::Nat, ty),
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
                Ok(Expr::method(
                    left,
                    library::bits_int_method(name),
                    [],
                    vec![right],
                ))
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
        let Some(target) = self.library.call(&call.callee, &args, ty) else {
            unsupported!(Unsupported::Callee(name.clone()));
        };
        let widths = target.const_generic_args(&call.params, &args);
        Ok(match target {
            Target::Machine(method) => {
                let receiver = Expr::path(STATE_NAME);
                Expr::method(receiver, method, widths, self.arguments(&call.args)?)
            }
            Target::Method(method) => {
                // `target` names a method only where the first argument is a
                // bitvector, so there is one here to receive it.
                let Some((receiver, rest)) = call.args.split_first() else {
                    fail!("the library names {name} a method, which takes no receiver");
                };
                Expr::method(self.expr(receiver)?, method, widths, self.arguments(rest)?)
            }
            Target::Associated { class, name } => {
                let path = class.push(PathSegment::generic(name, widths));
                Expr::call(path, self.arguments(&call.args)?)
            }
            Target::Free(name) => {
                Expr::call(Path::generic(name, widths), self.arguments(&call.args)?)
            }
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
                let run = library::bits_slice(offset, taken);
                Ok(Expr::method(value, run.ident, run.generics, Vec::new()))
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

    /// One bit of a bitvector at a position known only at runtime.
    fn bit(&self, bit: &ir::Bit) -> Result<Expr> {
        let value = self.expr(&bit.value)?;
        let index = self.integer_expr(&bit.index, Integer::Nat)?;
        Ok(Expr::method(value, library::BITS_BIT, [], vec![index]))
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

    /// A read of machine state.
    fn read(&self, read: &ir::Read) -> Result<Expr> {
        let global = Expr::field(Expr::path(STATE_NAME), library::global_name(&read.state));
        match (&read.access, self.library.modelled(&read.state)) {
            // A global modelled whole is read as it is.
            (ir::Access::Whole, Some(Modelled::Whole)) => Ok(global),
            // A collection's fields are joined, most significant first.
            (ir::Access::Fields(names), Some(Modelled::Fields(fields))) => {
                let segments = accessed_fields(&read.state, fields, names)?
                    .into_iter()
                    .map(|field| Segment {
                        value: Expr::field(global.clone(), field.member()),
                        width: field.width(),
                    })
                    .collect();
                concatenated(segments)
            }
            // Anything else accesses state the machine does not model.
            (ir::Access::Whole, Some(Modelled::Fields(_)) | None)
            | (ir::Access::Fields(_), Some(Modelled::Whole) | None) => {
                unsupported!(Unsupported::State(read.state.clone()))
            }
        }
    }

    /// A call's arguments.
    ///
    /// Some library methods take `nat` arguments where it is known the value is
    /// non-negative, for example a register index asserted to be in the range 0
    /// to 31. In some cases, a Verus integer argument may instead have the type
    /// `int`. For this reason, `int` arguments are explicitly cast to the
    /// inferred type.
    fn arguments<'e>(&self, args: impl IntoIterator<Item = &'e ir::Expr>) -> Result<Vec<Expr>> {
        let mut passed = Vec::new();
        for arg in args {
            let value = self.expr(arg)?;
            if Integer::of(&arg.ty).is_some() && integer_expr_type(arg)? == Integer::Int {
                passed.push(Expr::cast(value, Type::Infer));
            } else {
                passed.push(value);
            }
        }
        Ok(passed)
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

/// The Verus type a value of an ASL type takes.
fn type_of(ty: &ir::Ty) -> Result<Type> {
    Ok(match ty {
        ir::Ty::Bits(width) => Type::Path(library::bits_path(*width)),
        ir::Ty::Bool => Type::Bool,
        ir::Ty::Int(_) => Integer::of(ty)
            .context("an integer takes one of Verus's two integer types")?
            .ty(),
        ir::Ty::Named(name) => Type::named(library::type_name(name)),
        ir::Ty::Str | ir::Ty::Tuple(_) => fail!("{ty} has no Verus type"),
    })
}

/// The integer type Verus infers for an integer expression.
///
/// The semantics type every integer operation's result as a plain `integer`.
/// However, Verus integer type inference depends on the operation and operand
/// types. For example a sum of two `nat`s is `nat`, but the subtraction is
/// `int`. This function determines the integer type Verus would infer for a
/// given expression.
fn integer_expr_type(expr: &ir::Expr) -> Result<Integer> {
    let declared =
        Integer::of(&expr.ty).context("the value at an integer position is not an integer")?;
    // Integer literal.
    if let ir::ExprKind::Int(value) = &expr.kind {
        if *value >= BigInt::ZERO {
            return Ok(Integer::Nat);
        }
        return Ok(Integer::Int);
    }
    // Binary operation.
    let ir::ExprKind::Binop(node) = &expr.kind else {
        return Ok(declared);
    };
    Ok(match node.op {
        ir::Binop::Add | ir::Binop::Mul => {
            let left = integer_expr_type(&node.left)?;
            let right = integer_expr_type(&node.right)?;
            if left == Integer::Nat && right == Integer::Nat {
                Integer::Nat
            } else {
                Integer::Int
            }
        }
        ir::Binop::Sub => Integer::Int,
        ir::Binop::And
        | ir::Binop::Or
        | ir::Binop::Xor
        | ir::Binop::Div
        | ir::Binop::Divrm
        | ir::Binop::Mod
        | ir::Binop::Shl
        | ir::Binop::Shr
        | ir::Binop::Pow
        | ir::Binop::Eq
        | ir::Binop::Ne
        | ir::Binop::Lt
        | ir::Binop::Le
        | ir::Binop::Gt
        | ir::Binop::Ge
        | ir::Binop::Band
        | ir::Binop::Bor
        | ir::Binop::Impl
        | ir::Binop::Beq => declared,
    })
}

/// A value of integer type `have`, cast to `want` where the two differ.
fn coerced(value: Expr, have: Integer, want: Integer) -> Expr {
    if have == want {
        return value;
    }
    Expr::cast(value, want.ty())
}

/// A statement that is the block's value, which nothing may follow.
fn ends_block(value: Expr, rest: &[ir::Stmt]) -> Result<Emitted> {
    if !rest.is_empty() {
        fail!("{} statements follow one that halts", rest.len());
    }
    Ok(Emitted::Value(value))
}

/// A call made for its effect, which the machine models only where it ends the
/// instruction.
fn retired(call: &ir::Call) -> Result<Expr> {
    let name = call.callee.name();
    if !library::ends_instruction(name) {
        unsupported!(Unsupported::Callee(name.clone()));
    }
    if call.effect != ir::Effect::NoReturn {
        fail!("{name} ends the instruction without halting");
    }
    Ok(execution(library::Outcome::Retired))
}

/// The specification's result: the machine, and how execution ended.
fn execution(outcome: library::Outcome) -> Expr {
    Expr::Struct(ExprStruct {
        path: library::execution_path(),
        fields: vec![
            FieldValue::shorthand(STATE_NAME),
            FieldValue::new(library::OUTCOME_FIELD, Expr::Path(outcome.path())),
        ],
        rest: None,
    })
}

/// The machine with one of its fields replaced.
fn machine_updating(field: FieldValue) -> Expr {
    Expr::Struct(ExprStruct {
        path: library::machine_path(),
        fields: vec![field],
        rest: Some(Box::new(Expr::path(STATE_NAME))),
    })
}

/// What a conditional binds, as the pattern its value is bound to.
fn bound_pattern(node: &ir::If, joins: Joins) -> Pat {
    let mut names = match joins {
        Joins::Machine => vec![Pat::Ident(STATE_NAME.to_string())],
        Joins::NamesOnly => Vec::new(),
    };
    names.extend(node.binds.iter().map(|bind| Pat::Ident(bind.name.clone())));
    match names.len() {
        1 => names.pop().expect("one name bound"),
        _ => Pat::Tuple(names),
    }
}

/// The `else` branch for a block.
///
/// Builds an `else if` when the block is only a conditional.
fn else_branch(block: Block) -> Else {
    if !block.locals.is_empty() {
        return Else::Block(block);
    }
    let Expr::If(conditional) = *block.tail else {
        return Else::Block(block);
    };
    Else::If(conditional)
}

/// Reports whether some path through a block ends the specification.
///
/// A statement that halts is its block's last, so a path ends either there or
/// inside a conditional.
fn ends_on_some_path(block: &ir::Block) -> bool {
    match block.halted_by() {
        // An unreachable path has no value of its own, so it stands where one
        // is wanted rather than ending the specification.
        None | Some(ir::Stmt::Unreachable) => {}
        Some(_) => return true,
    }
    block.stmts.iter().any(|stmt| match stmt {
        ir::Stmt::If(node) => ends_on_some_path(&node.then) || ends_on_some_path(&node.otherwise),
        ir::Stmt::Let(_)
        | ir::Stmt::LetTuple(_)
        | ir::Stmt::Call(_)
        | ir::Stmt::Assign(_)
        | ir::Stmt::Write(_)
        | ir::Stmt::Assert(_)
        | ir::Stmt::Unreachable
        | ir::Stmt::Undefined => false,
    })
}

/// The fields of a collection that an access names, most significant first.
fn accessed_fields<'a>(
    state: &str,
    fields: &'a [library::Field],
    names: &[ir::Name],
) -> Result<Vec<&'a library::Field>> {
    names
        .iter()
        .map(
            |name| match fields.iter().find(|field| field.name() == name) {
                Some(field) => Ok(field),
                None => unsupported!(Unsupported::State(format!("{state}.{name}"))),
            },
        )
        .collect()
}

/// What a collection holds after a write of some of its fields, each taking its
/// own run of the value.
fn collection(
    state: &str,
    modelled: &[library::Field],
    accessed: &[&library::Field],
    value: &Expr,
) -> Expr {
    let mut offset: u32 = accessed.iter().map(|field| field.width()).sum();
    let mut fields = Vec::new();
    for field in accessed {
        offset -= field.width();
        let taken = library::bits_slice(u64::from(offset), u64::from(field.width()));
        fields.push(FieldValue::new(
            field.member(),
            Expr::method(value.clone(), taken.ident, taken.generics, Vec::new()),
        ));
    }
    // A field the write leaves out keeps what it held.
    let rest = if accessed.len() < modelled.len() {
        let global = library::global_name(state);
        Some(Box::new(Expr::field(Expr::path(STATE_NAME), global)))
    } else {
        None
    };
    Expr::Struct(ExprStruct {
        path: Path::plain(library::type_name(state)),
        fields,
        rest,
    })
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
