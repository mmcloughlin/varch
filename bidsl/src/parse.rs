//! Parser for the bidirectional DSL.

use std::fmt;

use pest::Parser as _;
use pest::iterators::{Pair, Pairs};
use pest::pratt_parser::{Assoc, Op, PrattParser};
use pest_derive::Parser;

use crate::bi::{
    self, Bound, Bounded, Ctx, CtxParam, Decl, DeclEnum, DeclKind, DeclMapping, DeclStruct, Dir,
    Expr, ExprBinary, ExprKind, Field, FieldValue, FieldValueKind, File, FileId, Ident, Import,
    ImportTarget, LineCol, Loc, MappingParam, MatchArm, MatchCase, Pos, Positioned, Stmt,
    StmtAssign, StmtCall, StmtKind, StmtMatch, Value, ValueField, ValueKind, ValueStruct, Variant,
};
use crate::types::{Type, Uint};

/// Parse error with source location information.
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct ParseError {
    message: String,
    line_col: LineCol,
}

impl ParseError {
    fn from_pest<R: pest::RuleType>(err: &pest::error::Error<R>) -> Self {
        let (line, col) = match err.line_col {
            pest::error::LineColLocation::Pos((line, col))
            | pest::error::LineColLocation::Span((line, col), _) => (line, col),
        };
        Self {
            message: err.to_string(),
            line_col: LineCol::at(line, col),
        }
    }
}

#[derive(Parser)]
#[grammar = "src/bidsl.pest"]
struct BidslParser;

/// Bidirectional DSL parser for one file.
pub struct Parser {
    pratt: PrattParser<Rule>,
    file: FileId,
}

// Written out because pest's `PrattParser` has no `Debug`. The table it holds
// is the operator precedence built once in `new`, the same for every parser.
impl fmt::Debug for Parser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parser").finish_non_exhaustive()
    }
}

impl Parser {
    /// A parser for the file `file`, whose positions it stamps.
    pub fn new(file: FileId) -> Self {
        let pratt = PrattParser::new()
            .op(Op::infix(Rule::op_or, Assoc::Left))
            .op(Op::infix(Rule::op_and, Assoc::Left))
            .op(Op::infix(Rule::op_eq, Assoc::Left) | Op::infix(Rule::op_ne, Assoc::Left));
        Self { pratt, file }
    }

    /// Parse a bidirectional DSL source string into a `bi::File`.
    pub fn parse(&self, input: &str) -> Result<File, ParseError> {
        let pairs =
            BidslParser::parse(Rule::program, input).map_err(|e| ParseError::from_pest(&e))?;
        let program_pair = pairs.into_iter().next().unwrap();
        Ok(self.build_file(program_pair))
    }

    fn build_file(&self, pair: Pair<'_, Rule>) -> File {
        let mut imports = Vec::new();
        let mut decls = Vec::new();
        for p in pair.into_inner() {
            match p.as_rule() {
                Rule::import => imports.push(self.parse_import(p)),
                Rule::decl => decls.push(self.parse_decl(p.into_inner().next().unwrap())),
                _ => {}
            }
        }
        File { imports, decls }
    }

    fn parse_import(&self, pair: Pair<'_, Rule>) -> Import {
        let pos = self.pos(&pair);
        let name = pair.into_inner().next().unwrap().as_str().to_string();
        Import {
            pos,
            target: ImportTarget::from(name),
        }
    }

    /// The position `pair` was written at.
    fn pos(&self, pair: &Pair<'_, Rule>) -> Pos {
        let (line, col) = pair.line_col();
        Pos::Loc(Loc {
            file: self.file,
            line_col: LineCol::at(line, col),
        })
    }

    /// The identifier `pair` contains, with its position.
    fn ident(&self, pair: &Pair<'_, Rule>) -> Ident {
        Ident::new(pair.as_str(), self.pos(pair))
    }

    fn parse_decl(&self, pair: Pair<'_, Rule>) -> Decl {
        let pos = self.pos(&pair);
        let kind = match pair.as_rule() {
            Rule::decl_enum => DeclKind::Enum(self.parse_decl_enum(pair)),
            Rule::decl_struct => DeclKind::Struct(self.parse_decl_struct(pair)),
            Rule::decl_mapping => DeclKind::Mapping(self.parse_decl_mapping(pair)),
            _ => unreachable!(),
        };
        Positioned::new(pos, kind)
    }

    fn parse_decl_enum(&self, pair: Pair<'_, Rule>) -> DeclEnum {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let variants = inner
            .filter(|p| p.as_rule() == Rule::ident)
            .map(|p| self.ident(&p))
            .collect();
        DeclEnum { name, variants }
    }

    fn parse_decl_struct(&self, pair: Pair<'_, Rule>) -> DeclStruct {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let fields = inner
            .filter(|p| p.as_rule() == Rule::field)
            .map(|p| self.parse_field(p))
            .collect();
        DeclStruct { name, fields }
    }

    fn parse_field(&self, pair: Pair<'_, Rule>) -> Field {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let ty = self.parse_ty(inner.next().unwrap());
        Field { name, ty }
    }

    fn parse_ty(&self, pair: Pair<'_, Rule>) -> Type {
        let inner = pair.into_inner().next().unwrap();
        match inner.as_rule() {
            Rule::ty_bits => {
                let n: u8 = inner.into_inner().next().unwrap().as_str().parse().unwrap();
                Type::Bits(n)
            }
            Rule::ty_bounded => {
                let mut parts = inner.into_inner();
                let backing = match parts.next().unwrap().as_str() {
                    "u8" => Uint::U8,
                    "u16" => Uint::U16,
                    _ => unreachable!(),
                };
                let max = self.parse_bound(parts.next().unwrap());
                Type::Bounded(Bounded { backing, max })
            }
            Rule::ty_tuple => Type::Tuple(inner.into_inner().map(|p| self.parse_ty(p)).collect()),
            Rule::ty_named => Type::Named(self.ident(&inner)),
            _ => unreachable!(),
        }
    }

    fn parse_bound(&self, pair: Pair<'_, Rule>) -> Bound {
        let inner = pair.into_inner().next().unwrap();
        match inner.as_rule() {
            Rule::number => Bound::Lit(inner.as_str().parse().unwrap()),
            Rule::ident => Bound::Var(self.ident(&inner)),
            _ => unreachable!(),
        }
    }

    fn parse_decl_mapping(&self, pair: Pair<'_, Rule>) -> DeclMapping {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let left = self.parse_mapping_param(inner.next().unwrap());
        let right = self.parse_mapping_param(inner.next().unwrap());

        let mut context = Vec::new();
        let mut body = Vec::new();

        for p in inner {
            match p.as_rule() {
                Rule::context_clause => {
                    context = p.into_inner().map(|p| self.parse_ctx_param(p)).collect();
                }
                Rule::stmt => {
                    body.push(self.parse_stmt(p.into_inner().next().unwrap()));
                }
                _ => unreachable!(),
            }
        }

        DeclMapping {
            name,
            left,
            right,
            context,
            body,
        }
    }

    fn parse_mapping_param(&self, pair: Pair<'_, Rule>) -> MappingParam {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let ty = self.parse_ty(inner.next().unwrap());
        MappingParam { name, ty }
    }

    fn parse_ctx_param(&self, pair: Pair<'_, Rule>) -> CtxParam {
        let mut inner = pair.into_inner();
        let first = inner.next().unwrap();
        let (dir, name) = if first.as_rule() == Rule::dir {
            (
                Some(self.parse_dir(&first)),
                self.ident(&inner.next().unwrap()),
            )
        } else {
            (None, self.ident(&first))
        };
        let ty = self.parse_ty(inner.next().unwrap());
        CtxParam { dir, name, ty }
    }

    fn parse_dir(&self, pair: &Pair<'_, Rule>) -> Dir {
        match pair.as_str() {
            "back" => Dir::Backward,
            "fwd" => Dir::Forward,
            _ => unreachable!(),
        }
    }

    fn parse_stmt(&self, pair: Pair<'_, Rule>) -> Stmt {
        let pos = self.pos(&pair);
        let kind = match pair.as_rule() {
            Rule::stmt_assign => StmtKind::Assign(self.parse_stmt_assign(pair)),
            Rule::stmt_call => StmtKind::Call(self.parse_stmt_call(pair)),
            Rule::stmt_match => StmtKind::Match(self.parse_stmt_match(pair)),
            _ => unreachable!(),
        };
        Positioned::new(pos, kind)
    }

    fn parse_stmt_assign(&self, pair: Pair<'_, Rule>) -> StmtAssign {
        let mut inner = pair.into_inner();
        let left = self.parse_value(inner.next().unwrap());
        let right = self.parse_value(inner.next().unwrap());
        StmtAssign { left, right }
    }

    fn parse_stmt_call(&self, pair: Pair<'_, Rule>) -> StmtCall {
        let mut inner = pair.into_inner();
        let left = self.parse_value(inner.next().unwrap());
        let func = self.ident(&inner.next().unwrap());
        let next = inner.next().unwrap();
        let (context, right) = if next.as_rule() == Rule::call_args {
            let context = next.into_inner().map(|p| self.parse_ctx_arg(p)).collect();
            (context, self.parse_value(inner.next().unwrap()))
        } else {
            (Vec::new(), self.parse_value(next))
        };
        StmtCall {
            left,
            func,
            context,
            right,
        }
    }

    fn parse_ctx_arg(&self, pair: Pair<'_, Rule>) -> Ctx {
        let mut inner = pair.into_inner();
        let first = inner.next().unwrap();
        let (dir, name) = if first.as_rule() == Rule::dir {
            (
                Some(self.parse_dir(&first)),
                self.ident(&inner.next().unwrap()),
            )
        } else {
            (None, self.ident(&first))
        };
        let value = self.parse_expr(inner.next().unwrap().into_inner());
        Ctx { dir, name, value }
    }

    fn parse_stmt_match(&self, pair: Pair<'_, Rule>) -> StmtMatch {
        let mut inner = pair.into_inner();
        let left = self.parse_var(&inner.next().unwrap());
        let right = self.parse_var(&inner.next().unwrap());
        let cases = inner.map(|p| self.parse_match_case(p)).collect();
        StmtMatch { left, right, cases }
    }

    fn parse_match_case(&self, pair: Pair<'_, Rule>) -> MatchCase {
        let mut inner = pair.into_inner();
        let left = self.parse_match_arm(inner.next().unwrap());
        let right = self.parse_match_arm(inner.next().unwrap());
        MatchCase { left, right }
    }

    fn parse_match_arm(&self, pair: Pair<'_, Rule>) -> MatchArm {
        let mut inner = pair.into_inner();
        let value = self.parse_value(inner.next().unwrap());
        let guard = inner
            .next()
            .map(|p| self.parse_expr(p.into_inner().next().unwrap().into_inner()));
        MatchArm { value, guard }
    }

    fn parse_value(&self, pair: Pair<'_, Rule>) -> Value {
        let inner = pair.into_inner().next().unwrap();
        let pos = self.pos(&inner);
        let kind = match inner.as_rule() {
            Rule::value_var => ValueKind::Var(self.ident(&inner)),
            Rule::value_lit => ValueKind::BitsLit(
                inner
                    .as_str()
                    .parse()
                    .expect("bits_lit grammar guarantees a valid binary literal"),
            ),
            Rule::value_variant => ValueKind::Variant(self.parse_variant(inner)),
            Rule::value_struct => ValueKind::Struct(self.parse_value_struct(inner)),
            Rule::value_tuple => {
                ValueKind::Tuple(inner.into_inner().map(|p| self.parse_value(p)).collect())
            }
            _ => unreachable!(),
        };
        Positioned::new(pos, kind)
    }

    fn parse_value_struct(&self, pair: Pair<'_, Rule>) -> ValueStruct {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let field_list = inner.next().unwrap();
        let fields = field_list
            .into_inner()
            .map(|p| self.parse_value_field(p))
            .collect();
        ValueStruct { name, fields }
    }

    fn parse_value_field(&self, pair: Pair<'_, Rule>) -> ValueField {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let value = inner.next().map(|p| self.parse_field_value(p));
        ValueField { name, value }
    }

    fn parse_field_value(&self, pair: Pair<'_, Rule>) -> FieldValue {
        let inner = pair.into_inner().next().unwrap();
        let pos = self.pos(&inner);
        let kind = match inner.as_rule() {
            Rule::field_value_var => FieldValueKind::Var(self.ident(&inner)),
            Rule::field_value_variant => FieldValueKind::Variant(self.parse_variant(inner)),
            Rule::field_value_default => {
                let expr = self.parse_expr(inner.into_inner().next().unwrap().into_inner());
                FieldValueKind::Default(expr)
            }
            _ => unreachable!(),
        };
        Positioned::new(pos, kind)
    }

    fn parse_var(&self, pair: &Pair<'_, Rule>) -> Value {
        let pos = self.pos(pair);
        Positioned::new(pos, ValueKind::Var(self.ident(pair)))
    }

    fn parse_variant(&self, pair: Pair<'_, Rule>) -> Variant {
        let mut parts = pair.into_inner();
        Variant {
            enum_name: self.ident(&parts.next().unwrap()),
            variant: self.ident(&parts.next().unwrap()),
        }
    }

    fn parse_expr(&self, pairs: Pairs<'_, Rule>) -> Expr {
        self.pratt
            .map_primary(|primary| {
                let pos = self.pos(&primary);
                let kind = match primary.as_rule() {
                    Rule::expr_var => ExprKind::Var(self.ident(&primary)),
                    Rule::expr_lit => ExprKind::BitsLit(
                        primary
                            .as_str()
                            .parse()
                            .expect("bits_lit grammar guarantees a valid binary literal"),
                    ),
                    Rule::expr_variant => ExprKind::Variant(self.parse_variant(primary)),
                    _ => unreachable!(),
                };
                Positioned::new(pos, kind)
            })
            .map_infix(|left, op, right| {
                let pos = left.pos;
                let op = match op.as_rule() {
                    Rule::op_eq => bi::BinOp::Eq,
                    Rule::op_ne => bi::BinOp::Ne,
                    Rule::op_or => bi::BinOp::Or,
                    Rule::op_and => bi::BinOp::And,
                    _ => unreachable!(),
                };
                Positioned::new(
                    pos,
                    ExprKind::Binary(Box::new(ExprBinary { op, left, right })),
                )
            })
            .parse(pairs)
    }
}
