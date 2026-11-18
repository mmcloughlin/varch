//! Parsing pseudocode into the syntax tree.

use std::str::FromStr;

use anyhow::{Context as _, Result};
use pest::Parser as _;
use pest::iterators::Pair;
use pest_derive::Parser;

use crate::{
    Atomicity, Base, Expr, ExprBinary, ExprCall, ExprCast, ExprConditional, ExprUnary, Lit, Place,
    Stmt, StmtAssign, StmtBranch, Type, UnOp,
};

#[derive(Parser)]
#[grammar = "src/notation.pest"]
struct NotationParser;

impl FromStr for Stmt {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        let stmt = NotationParser::parse(Rule::text, text)?
            .next()
            .expect("parse has a text pair")
            .into_inner()
            .next()
            .expect("text has a statement");
        build_stmt(stmt)
    }
}

impl FromStr for Expr {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        let expr = NotationParser::parse(Rule::expr_text, text)?
            .next()
            .expect("parse has an expression text pair")
            .into_inner()
            .next()
            .expect("expression text has an expression");
        build_expr(expr)
    }
}

impl Lit {
    /// A literal from its digits in a base.
    fn from_str_base(digits: &str, base: Base) -> Result<Self> {
        let value = u64::from_str_radix(digits, base.radix())
            .with_context(|| format!("literal {digits:?} in base {}", base.radix()))?;
        Ok(Lit { value, base })
    }
}

fn build_stmt(pair: Pair<'_, Rule>) -> Result<Stmt> {
    Ok(match pair.as_rule() {
        Rule::assign => Stmt::Assign(build_assign(pair)?),
        Rule::branch => Stmt::Branch(build_branch(pair)?),
        Rule::goto => {
            let target = pair.into_inner().next().expect("goto has a target");
            Stmt::Goto(target.as_str().parse()?)
        }
        Rule::call => {
            let target = pair.into_inner().next().expect("call has a target");
            Stmt::Call(build_expr(target)?)
        }
        Rule::return_stmt => Stmt::Return,
        rule => unreachable!("unexpected rule under statement: {rule:?}"),
    })
}

fn build_assign(pair: Pair<'_, Rule>) -> Result<StmtAssign> {
    let mut inner = pair.into_inner().peekable();
    let atomicity = match inner.next_if(|pair| pair.as_rule() == Rule::atomic) {
        Some(_) => Atomicity::Atomic,
        None => Atomicity::Plain,
    };
    let place = build_place(inner.next().expect("assign has a place"))?;
    let op = inner
        .next()
        .expect("assign has an operator")
        .as_str()
        .parse()?;
    let value = build_expr(inner.next().expect("assign has a value"))?;
    Ok(StmtAssign {
        atomicity,
        place,
        op,
        value,
    })
}

fn build_branch(pair: Pair<'_, Rule>) -> Result<StmtBranch> {
    let mut inner = pair.into_inner();
    let cond = build_expr(inner.next().expect("branch has a condition"))?;
    let target = inner
        .next()
        .expect("branch has a target")
        .as_str()
        .parse()?;
    Ok(StmtBranch { cond, target })
}

fn build_place(pair: Pair<'_, Rule>) -> Result<Place> {
    let inner = pair.into_inner().next().expect("place has one child");
    Ok(match inner.as_rule() {
        Rule::deref => {
            let address = inner.into_inner().next().expect("deref has an operand");
            Place::Deref(Box::new(build_expr(address)?))
        }
        Rule::field => Place::Field(inner.as_str().parse()?),
        Rule::ident => Place::Ident(inner.as_str().to_string()),
        rule => unreachable!("unexpected rule under place: {rule:?}"),
    })
}

fn build_expr(pair: Pair<'_, Rule>) -> Result<Expr> {
    Ok(match pair.as_rule() {
        Rule::field => Expr::Field(pair.as_str().parse()?),
        Rule::ident => Expr::Ident(pair.as_str().to_string()),
        Rule::decimal => Expr::Lit(Lit::from_str_base(pair.as_str(), Base::Decimal)?),
        Rule::hexadecimal => {
            let digits = pair.into_inner().next().expect("hexadecimal has digits");
            Expr::Lit(Lit::from_str_base(digits.as_str(), Base::Hexadecimal)?)
        }
        Rule::negate => Expr::Unary(build_unary(UnOp::Neg, pair)?),
        Rule::deref => Expr::Unary(build_unary(UnOp::Deref, pair)?),
        Rule::binary => Expr::Binary(build_binary(pair)?),
        Rule::cast => Expr::Cast(build_cast(pair)?),
        Rule::call_expr => Expr::Call(build_call(pair)?),
        Rule::conditional => Expr::Conditional(build_conditional(pair)?),
        rule => unreachable!("unexpected rule under expr: {rule:?}"),
    })
}

fn build_unary(op: UnOp, pair: Pair<'_, Rule>) -> Result<ExprUnary> {
    let expr = pair.into_inner().next().expect("unary has an operand");
    Ok(ExprUnary {
        op,
        expr: Box::new(build_expr(expr)?),
    })
}

fn build_binary(pair: Pair<'_, Rule>) -> Result<ExprBinary> {
    let mut inner = pair.into_inner();
    let left = build_expr(inner.next().expect("binary has a left operand"))?;
    let op = inner
        .next()
        .expect("binary has an operator")
        .as_str()
        .parse()?;
    let right = build_expr(inner.next().expect("binary has a right operand"))?;
    Ok(ExprBinary {
        op,
        left: Box::new(left),
        right: Box::new(right),
    })
}

fn build_cast(pair: Pair<'_, Rule>) -> Result<ExprCast> {
    let mut inner = pair.into_inner().peekable();
    let int_type = inner.next().expect("cast has a type").as_str().parse()?;
    let ty = match inner.next_if(|pair| pair.as_rule() == Rule::pointer) {
        Some(_) => Type::Pointer(int_type),
        None => Type::Int(int_type),
    };
    let expr = build_expr(inner.next().expect("cast has an operand"))?;
    Ok(ExprCast {
        ty,
        expr: Box::new(expr),
    })
}

fn build_call(pair: Pair<'_, Rule>) -> Result<ExprCall> {
    let mut inner = pair.into_inner();
    let func = inner
        .next()
        .expect("call has a function")
        .as_str()
        .to_string();
    let args = inner.map(build_expr).collect::<Result<Vec<_>>>()?;
    Ok(ExprCall { func, args })
}

fn build_conditional(pair: Pair<'_, Rule>) -> Result<ExprConditional> {
    let mut inner = pair.into_inner();
    let cond = build_expr(inner.next().expect("conditional has a condition"))?;
    let then_branch = build_expr(inner.next().expect("conditional has a then branch"))?;
    let else_branch = build_expr(inner.next().expect("conditional has an else branch"))?;
    Ok(ExprConditional {
        cond: Box::new(cond),
        then_branch: Box::new(then_branch),
        else_branch: Box::new(else_branch),
    })
}
