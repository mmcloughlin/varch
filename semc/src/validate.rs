//! Validating that semantics are well formed.
//!
//! Validation checks IR invariants that the types do not enforce.

// Apply strict enum matching, so semantics IR nodes must be explicitly handled.
#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::{HashMap, HashSet};
use std::fmt;

use strum::IntoStaticStr;

use crate::ir::{Binder, Block, Expr, ExprKind, Field, If, LetTuple, Name, Semantics, Stmt, Ty};

/// A checked property of well-formed semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, IntoStaticStr)]
#[strum(serialize_all = "kebab-case")]
pub enum Property {
    /// Every name read is bound, and in scope where it is read.
    NameIsInScope,
    /// No name is bound twice.
    NameIsBoundOnce,
    /// A block's exit says it halts exactly when it ends in something that
    /// halts.
    ExitAgreesWithEnd,
    /// Nothing follows a statement that halts.
    HaltingStatementIsLast,
    /// A block yields one value per name its conditional binds, at that
    /// name's type.
    YieldsMatchBinds,
    /// A binding's declared type is the type of the value it binds.
    BindingTypesAgree,
    /// A name is read at the type it was bound at.
    ReadTypesAgree,
}

impl Property {
    /// A short stable name, distinct for each property.
    pub fn label(self) -> &'static str {
        self.into()
    }
}

impl fmt::Display for Property {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// A violation of a well-formedness property.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    pub property: Property,
    /// Why the property does not hold.
    pub detail: String,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.property, self.detail)
    }
}

/// Checks semantics for violations of well-formedness properties.
pub fn validate(semantics: &Semantics) -> Vec<Violation> {
    let mut validator = Validator::new();
    // The encoding's free fields are bound before the body is entered.
    for param in &semantics.params {
        validator.bind(&param.name, &param.ty);
    }
    validator.walk_block(&semantics.body, &[]);
    validator.violations
}

/// A validator for one encoding's semantics.
///
/// Walks the tree, calling each check at the node it applies to, and gathers
/// every violation they report.
#[derive(Debug)]
struct Validator {
    /// Names visible here with the type each was bound at, innermost last.
    scopes: Vec<HashMap<Name, Ty>>,
    /// Every name bound anywhere, which nothing may bind again.
    bound: HashSet<Name>,
    violations: Vec<Violation>,
}

impl Validator {
    /// A validator with the parameters' scope open and nothing bound.
    fn new() -> Validator {
        Validator {
            scopes: vec![HashMap::new()],
            bound: HashSet::new(),
            violations: Vec::new(),
        }
    }

    fn report(&mut self, property: Property, detail: impl Into<String>) {
        self.violations.push(Violation {
            property,
            detail: detail.into(),
        });
    }

    /// Binds a name in the innermost scope open.
    ///
    /// Checks that the name is not bound anywhere else.
    fn bind(&mut self, name: &Name, ty: &Ty) {
        self.check_name_is_bound_once(name);
        self.bound.insert(name.clone());
        self.innermost().insert(name.clone(), ty.clone());
    }

    fn innermost(&mut self) -> &mut HashMap<Name, Ty> {
        self.scopes.last_mut().expect("a scope is always open")
    }

    /// The type a visible name was bound at.
    fn bound_type(&self, name: &str) -> Option<&Ty> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// Walks a block, and the names the conditional holding it binds.
    fn walk_block(&mut self, block: &Block, binds: &[Field]) {
        self.scopes.push(HashMap::new());
        for stmt in &block.stmts {
            self.walk_stmt(stmt);
        }
        if let Some(values) = block.values() {
            self.walk_exprs(values);
        }

        self.check_halting_statement_is_last(block);
        self.check_exit_agrees_with_end(block);
        self.check_yields_match_binds(block, binds);
        self.scopes.pop();
    }

    fn walk_stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Let(binding) => {
                self.walk_expr(&binding.value);
                self.check_binding_types_agree(&binding.name, &binding.ty, &binding.value.ty);
                self.bind(&binding.name, &binding.ty);
            }
            Stmt::LetTuple(binding) => {
                self.walk_expr(&binding.value);
                self.walk_tuple_binding(binding);
            }
            Stmt::Call(call) => self.walk_exprs(&call.args),
            Stmt::Assign(assign) => {
                self.walk_exprs(&assign.args);
                self.walk_expr(&assign.value);
            }
            Stmt::Write(write) => self.walk_expr(&write.value),
            Stmt::If(conditional) => self.walk_conditional(conditional),
            Stmt::Assert(condition) => self.walk_expr(condition),
            Stmt::Unreachable | Stmt::Undefined => {}
        }
    }

    fn walk_conditional(&mut self, conditional: &If) {
        self.walk_expr(&conditional.cond);
        self.walk_block(&conditional.then, &conditional.binds);
        self.walk_block(&conditional.otherwise, &conditional.binds);
        // What a conditional binds is visible after it, not inside its arms.
        for field in &conditional.binds {
            self.bind(&field.name, &field.ty);
        }
    }

    fn walk_expr(&mut self, expr: &Expr) {
        match &expr.kind {
            ExprKind::Var(name) => self.check_read_types_agree(name, &expr.ty),
            ExprKind::Unop(unary) => self.walk_expr(&unary.operand),
            ExprKind::Binop(binary) => {
                self.walk_expr(&binary.left);
                self.walk_expr(&binary.right);
            }
            ExprKind::Atc(value) => self.walk_expr(value),
            ExprKind::Call(call) => self.walk_exprs(&call.args),
            ExprKind::Slice(slice) => self.walk_expr(&slice.value),
            ExprKind::Bit(bit) => {
                self.walk_expr(&bit.value);
                self.walk_expr(&bit.index);
            }
            ExprKind::Concat(parts) => self.walk_exprs(parts),
            ExprKind::GetField(field) => self.walk_expr(&field.value),
            // A literal reads nothing, and machine state is not a local.
            ExprKind::Int(_)
            | ExprKind::Bool(_)
            | ExprKind::Bits(_)
            | ExprKind::Label(_)
            | ExprKind::Str(_)
            | ExprKind::Read(_)
            | ExprKind::Arbitrary => {}
        }
    }

    fn walk_exprs(&mut self, exprs: &[Expr]) {
        for expr in exprs {
            self.walk_expr(expr);
        }
    }

    /// Reports a name read where it is not visible, or at another type.
    fn check_read_types_agree(&mut self, name: &Name, read: &Ty) {
        let Some(bound) = self.bound_type(name) else {
            return self.report(
                Property::NameIsInScope,
                format!("{name} is read where it is not in scope"),
            );
        };
        if bound != read {
            let detail = format!("{name} is bound at {bound} and read at {read}");
            self.report(Property::ReadTypesAgree, detail);
        }
    }

    /// Reports a binding whose declared type is not its value's.
    fn check_binding_types_agree(&mut self, name: &Name, bound: &Ty, value: &Ty) {
        if bound != value {
            let detail = format!("{name} is bound at {bound} to a value of {value}");
            self.report(Property::BindingTypesAgree, detail);
        }
    }

    /// Walks a tuple binding, checking each binder against its element.
    fn walk_tuple_binding(&mut self, binding: &LetTuple) {
        let Ty::Tuple(elements) = &binding.value.ty else {
            let detail = format!("a tuple binding takes a value of {}", binding.value.ty);
            return self.report(Property::BindingTypesAgree, detail);
        };
        if elements.len() != binding.binders.len() {
            let detail = format!(
                "{} binders take a value of {} elements",
                binding.binders.len(),
                elements.len()
            );
            return self.report(Property::BindingTypesAgree, detail);
        }
        for (binder, element) in binding.binders.iter().zip(elements) {
            let Binder::Bind(field) = binder else {
                continue;
            };
            self.check_binding_types_agree(&field.name, &field.ty, element);
            self.bind(&field.name, &field.ty);
        }
    }

    /// Reports a name that is bound already.
    fn check_name_is_bound_once(&mut self, name: &Name) {
        if self.bound.contains(name) {
            self.report(Property::NameIsBoundOnce, format!("{name} is bound again"));
        }
    }

    /// Reports a block whose exit and last statement disagree.
    fn check_exit_agrees_with_end(&mut self, block: &Block) {
        let ends_in_halt = block.stmts.last().is_some_and(Stmt::halts);
        match (block.halts(), ends_in_halt) {
            (true, false) => self.report(
                Property::ExitAgreesWithEnd,
                "a block halts and ends in nothing that halts",
            ),
            (false, true) => self.report(
                Property::ExitAgreesWithEnd,
                "a block falls through from a statement that halts",
            ),
            (true, true) | (false, false) => {}
        }
    }

    /// Reports a statement that halts with another after it.
    fn check_halting_statement_is_last(&mut self, block: &Block) {
        let Some((_, preceding)) = block.stmts.split_last() else {
            return;
        };
        for stmt in preceding {
            if stmt.halts() {
                self.report(
                    Property::HaltingStatementIsLast,
                    "a statement follows one that halts",
                );
            }
        }
    }

    /// Reports a block yielding values other than the ones its conditional
    /// binds.
    ///
    /// The body of the semantics is the same check with nothing bound, since
    /// nothing encloses it to take a value.
    fn check_yields_match_binds(&mut self, block: &Block, binds: &[Field]) {
        // A block that halts never reaches the point of yielding.
        let Some(values) = block.values() else {
            return;
        };
        if values.len() != binds.len() {
            self.report(
                Property::YieldsMatchBinds,
                format!(
                    "{} values are yielded for {} names",
                    values.len(),
                    binds.len()
                ),
            );
            return;
        }
        for (value, bind) in values.iter().zip(binds) {
            if value.ty != bind.ty {
                self.report(
                    Property::YieldsMatchBinds,
                    format!(
                        "{} is yielded for {}, which is {}",
                        value.ty, bind.name, bind.ty
                    ),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Property, validate};
    use crate::ir::{Block, Call, Effect, Exit, Expr, Field, If, Let, Semantics, Stmt, Ty};

    /// Semantics over one register field, with the given body.
    fn semantics(stmts: Vec<Stmt>, exit: Exit) -> Semantics {
        Semantics {
            encoding: "TEST".to_string(),
            function: "instr_test".to_string(),
            params: vec![Field::new("Rd", Ty::Bits(5))],
            body: Block { stmts, exit },
        }
    }

    /// A binding of a name to a value, at the value's own type.
    fn binding(name: &str, value: Expr) -> Stmt {
        Stmt::Let(Let {
            name: name.to_string(),
            ty: value.ty.clone(),
            value,
        })
    }

    /// A call the architecture declares `noreturn`.
    fn halting_call() -> Stmt {
        Stmt::Call(Call::new("Undefined", Effect::NoReturn, vec![]))
    }

    /// A block ending in a call that halts.
    fn halting_block() -> Block {
        Block::halting(vec![halting_call()])
    }

    /// A 32-bit zero, which several arms yield.
    fn word() -> Expr {
        Expr::bits(0u32, 32).expect("fits")
    }

    /// The properties reported, in the order they were found.
    fn properties(semantics: &Semantics) -> Vec<Property> {
        let mut found = Vec::new();
        for violation in validate(semantics) {
            found.push(violation.property);
        }
        found
    }

    /// Semantics the specializer could produce, reading a parameter.
    #[test]
    fn test_accepts_well_formed() {
        let semantics = semantics(
            vec![
                binding("n", Expr::int(3)),
                binding("operand", Expr::var("Rd", Ty::Bits(5))),
            ],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(validate(&semantics), Vec::new());
    }

    #[test]
    fn test_reports_unbound_read() {
        let semantics = semantics(
            vec![binding("copy", Expr::var("n", Ty::int()))],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(properties(&semantics), vec![Property::NameIsInScope]);
    }

    #[test]
    fn test_reports_mistyped_binding() {
        let binding = Stmt::Let(Let {
            name: "n".to_string(),
            ty: Ty::Bits(64),
            value: word(),
        });
        let semantics = semantics(vec![binding], Exit::Yield(Vec::new()));
        assert_eq!(properties(&semantics), vec![Property::BindingTypesAgree]);
    }

    #[test]
    fn test_reports_mistyped_read() {
        let semantics = semantics(
            vec![
                binding("n", word()),
                binding("copy", Expr::var("n", Ty::Bits(16))),
            ],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(properties(&semantics), vec![Property::ReadTypesAgree]);
    }

    #[test]
    fn test_reports_rebinding() {
        let semantics = semantics(
            vec![binding("n", Expr::int(3)), binding("n", Expr::int(4))],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(properties(&semantics), vec![Property::NameIsBoundOnce]);
    }

    #[test]
    fn test_reports_rebound_parameter() {
        let semantics = semantics(vec![binding("Rd", Expr::int(3))], Exit::Yield(Vec::new()));
        assert_eq!(properties(&semantics), vec![Property::NameIsBoundOnce]);
    }

    /// A name an arm binds for itself does not escape the arm.
    #[test]
    fn test_scopes_name_to_arm() {
        let arm = Block::plain(vec![binding("inner", Expr::int(1))]);
        let conditional =
            If::new(Vec::new(), Expr::bool(true), arm, Block::plain(vec![])).expect("builds");
        let semantics = semantics(
            vec![
                Stmt::If(conditional),
                binding("after", Expr::var("inner", Ty::int())),
            ],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(properties(&semantics), vec![Property::NameIsInScope]);
    }

    #[test]
    fn test_reports_false_halt() {
        let semantics = semantics(vec![binding("n", Expr::int(3))], Exit::Halt);
        assert_eq!(properties(&semantics), vec![Property::ExitAgreesWithEnd]);
    }

    #[test]
    fn test_reports_fallthrough_from_halt() {
        let semantics = semantics(vec![halting_call()], Exit::Yield(Vec::new()));
        assert_eq!(properties(&semantics), vec![Property::ExitAgreesWithEnd]);
    }

    #[test]
    fn test_accepts_halt() {
        let semantics = semantics(vec![halting_call()], Exit::Halt);
        assert_eq!(validate(&semantics), Vec::new());
    }

    #[test]
    fn test_reports_statement_after_halt() {
        let semantics = semantics(
            vec![halting_call(), binding("n", Expr::int(3))],
            Exit::Yield(Vec::new()),
        );
        assert_eq!(
            properties(&semantics),
            vec![Property::HaltingStatementIsLast]
        );
    }

    /// The count is what the constructor checks, so the conditional is built
    /// as hand-written and deserialized semantics are, without it.
    #[test]
    fn test_reports_arm_yield_count() {
        let conditional = If {
            binds: vec![Field::new("chosen", Ty::Bits(32))],
            cond: Expr::bool(true),
            then: Block::yielding(vec![], vec![word()]),
            otherwise: Block::plain(vec![]),
        };
        let semantics = semantics(vec![Stmt::If(conditional)], Exit::Yield(Vec::new()));
        assert_eq!(properties(&semantics), vec![Property::YieldsMatchBinds]);
    }

    #[test]
    fn test_reports_arm_yield_type() {
        let wide = Block::yielding(vec![], vec![Expr::bits(0u32, 64).expect("fits")]);
        let conditional = If::new(
            vec![Field::new("chosen", Ty::Bits(32))],
            Expr::bool(true),
            wide,
            Block::yielding(vec![], vec![word()]),
        )
        .expect("builds");
        let semantics = semantics(vec![Stmt::If(conditional)], Exit::Yield(Vec::new()));
        assert_eq!(properties(&semantics), vec![Property::YieldsMatchBinds]);
    }

    /// An arm that halts yields nothing, and owes its conditional nothing.
    #[test]
    fn test_accepts_halting_arm() {
        let conditional = If::new(
            vec![Field::new("chosen", Ty::Bits(32))],
            Expr::bool(true),
            halting_block(),
            Block::yielding(vec![], vec![word()]),
        )
        .expect("builds");
        let semantics = semantics(vec![Stmt::If(conditional)], Exit::Yield(Vec::new()));
        assert_eq!(validate(&semantics), Vec::new());
    }

    /// Nothing encloses the body, so it has nothing to yield to.
    #[test]
    fn test_reports_body_yield() {
        let semantics = semantics(Vec::new(), Exit::Yield(vec![Expr::int(1)]));
        assert_eq!(properties(&semantics), vec![Property::YieldsMatchBinds]);
    }

    #[test]
    fn test_accumulates_violations() {
        let semantics = semantics(
            vec![
                binding("x", Expr::var("n", Ty::int())),
                binding("x", Expr::var("n", Ty::int())),
            ],
            Exit::Halt,
        );
        assert_eq!(
            properties(&semantics),
            vec![
                Property::NameIsInScope,
                Property::NameIsInScope,
                Property::NameIsBoundOnce,
                Property::ExitAgreesWithEnd,
            ]
        );
    }

    #[test]
    fn test_names_properties() {
        assert_eq!(Property::NameIsBoundOnce.label(), "name-is-bound-once");
        assert_eq!(
            Property::HaltingStatementIsLast.to_string(),
            "halting-statement-is-last"
        );
    }
}
