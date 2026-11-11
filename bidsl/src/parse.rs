//! Parser for the bidirectional DSL.

use std::ffi::OsStr;
use std::fmt;
use std::path::Path;

use anyhow::Context;
use pest::Parser as _;
use pest::iterators::{Pair, Pairs};
use pest::pratt_parser::{Assoc, Op, PrattParser};
use pest_derive::Parser;

use crate::bi::{
    self, Apply, BitsLit, Clause, Decl, DeclEnum, DeclExternType, DeclKind, DeclMapping,
    DeclStruct, Ends, Expr, ExprKind, Field, File, FileId, Ident, LineCol, Loc, Map, MappingEnd,
    MappingParam, Operation, Pos, Positioned, Signature, Value, ValueField, ValueKind, ValueStruct,
    Variant,
};
use crate::diag::{Error, Reported};
use crate::source::{Files, Origin};
use crate::types::{BackingType, Comparison, Int, Predicate, Progression, Refined, Type};

/// A source file compiled into the binary.
#[derive(Debug, Clone, Copy)]
pub struct Embedded {
    pub path: &'static str,
    pub text: &'static str,
}

impl Embedded {
    pub fn parse(&self) -> anyhow::Result<File> {
        let path = Path::new(self.path);
        let name = path
            .file_stem()
            .and_then(OsStr::to_str)
            .with_context(|| format!("no module name in {}", path.display()))?;
        let mut files = Files::new();
        let id = files.add(name, Origin::Path(path.to_path_buf()))?;
        Parser::new(id).parse(self.text).reported(&files)
    }
}

/// Embed the source file at `path`.
///
/// The path is relative to the calling crate's root.
#[macro_export]
macro_rules! embed {
    ($path:literal) => {
        $crate::parse::Embedded {
            path: concat!(env!("CARGO_MANIFEST_DIR"), "/", $path),
            text: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)),
        }
    };
}

#[derive(Parser)]
#[grammar = "src/bidsl.pest"]
struct BidslParser;

/// Bidirectional DSL parser for one file.
pub struct Parser {
    file: FileId,
    pratt: PrattParser<Rule>,
}

impl fmt::Debug for Parser {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Parser")
            .field("file", &self.file)
            .finish_non_exhaustive()
    }
}

impl Parser {
    /// A parser for the file `file`, whose positions it stamps.
    pub fn new(file: FileId) -> Self {
        let pratt = PrattParser::new()
            .op(Op::infix(Rule::pred_or, Assoc::Left))
            .op(Op::infix(Rule::pred_and, Assoc::Left))
            .op(Op::prefix(Rule::pred_not));
        Self { file, pratt }
    }

    /// Parse a bidirectional DSL source string into a `bi::File`.
    pub fn parse(&self, input: &str) -> Result<File, Error> {
        let pairs = BidslParser::parse(Rule::program, input).map_err(|e| self.pest_error(&e))?;
        let program_pair = pairs.into_iter().next().unwrap();
        self.build_file(program_pair)
    }

    fn build_file(&self, pair: Pair<'_, Rule>) -> Result<File, Error> {
        let decls = pair
            .into_inner()
            .filter(|p| p.as_rule() == Rule::decl)
            .map(|p| self.parse_decl(p.into_inner().next().unwrap()))
            .collect::<Result<_, _>>()?;
        Ok(File { decls })
    }

    /// The position `pair` was written at.
    fn pos(&self, pair: &Pair<'_, Rule>) -> Pos {
        self.loc(pair.line_col())
    }

    /// The position of this line and column in the file being parsed.
    fn loc(&self, (line, col): (usize, usize)) -> Pos {
        Pos::Loc(Loc {
            file: self.file,
            line_col: LineCol::at(line, col),
        })
    }

    /// A pest failure as a diagnostic.
    fn pest_error<R: pest::RuleType>(&self, err: &pest::error::Error<R>) -> Error {
        let at = match err.line_col {
            pest::error::LineColLocation::Pos(at) | pest::error::LineColLocation::Span(at, _) => at,
        };
        Error::new(self.loc(at), err.variant.message())
    }

    /// An error at this line and column.
    fn error_at(&self, at: (usize, usize), message: impl fmt::Display) -> Error {
        Error::new(self.loc(at), message.to_string())
    }

    /// The identifier `pair` contains, with its position.
    fn ident(&self, pair: &Pair<'_, Rule>) -> Ident {
        Ident::new(pair.as_str(), self.pos(pair))
    }

    fn parse_decl(&self, pair: Pair<'_, Rule>) -> Result<Decl, Error> {
        let pos = self.pos(&pair);
        let kind = match pair.as_rule() {
            Rule::decl_enum => DeclKind::Enum(self.parse_decl_enum(pair)),
            Rule::decl_struct => DeclKind::Struct(self.parse_decl_struct(pair)?),
            Rule::decl_extern_type => DeclKind::ExternType(self.parse_decl_extern_type(pair)),
            Rule::decl_mapping => DeclKind::Mapping(self.parse_decl_mapping(pair)?),
            Rule::decl_extern_mapping => {
                DeclKind::ExternMapping(self.parse_decl_extern_mapping(pair)?)
            }
            _ => unreachable!(),
        };
        Ok(Positioned::new(pos, kind))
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

    fn parse_decl_struct(&self, pair: Pair<'_, Rule>) -> Result<DeclStruct, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let fields = inner
            .filter(|p| p.as_rule() == Rule::field)
            .map(|p| self.parse_field(p))
            .collect::<Result<_, _>>()?;
        Ok(DeclStruct { name, fields })
    }

    fn parse_decl_extern_type(&self, pair: Pair<'_, Rule>) -> DeclExternType {
        let name = self.ident(&pair.into_inner().next().unwrap());
        DeclExternType { name }
    }

    fn parse_field(&self, pair: Pair<'_, Rule>) -> Result<Field, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let ty = self.parse_ty(inner.next().unwrap())?;
        Ok(Field { name, ty })
    }

    fn parse_ty(&self, pair: Pair<'_, Rule>) -> Result<Type, Error> {
        let inner = pair.into_inner().next().unwrap();
        Ok(match inner.as_rule() {
            Rule::ty_bits | Rule::ty_int => Type::Int(self.parse_int(inner)?),
            Rule::ty_refined => {
                let mut parts = inner.into_inner();
                let base = self.parse_int(parts.next().unwrap())?;
                let predicate = self.parse_pred(parts.next().unwrap().into_inner())?;
                Type::Refined(Refined { base, predicate })
            }
            Rule::ty_tuple => Type::Tuple(
                inner
                    .into_inner()
                    .map(|p| self.parse_ty(p))
                    .collect::<Result<_, _>>()?,
            ),
            Rule::ty_named => Type::Named(self.ident(&inner)),
            _ => unreachable!(),
        })
    }

    /// An integer type: `bits(5)`, or `u16(0..32760 by 8)`.
    fn parse_int(&self, pair: Pair<'_, Rule>) -> Result<Int, Error> {
        let at = pair.line_col();
        match pair.as_rule() {
            Rule::ty_bits => {
                let n: u8 = self.number(&pair.into_inner().next().unwrap())?;
                Int::bits(n).map_err(|e| self.error_at(at, e))
            }
            Rule::ty_int => {
                let mut parts = pair.into_inner();
                let backing: BackingType = parts
                    .next()
                    .unwrap()
                    .as_str()
                    .parse()
                    .expect("grammar guarantees a backing type");
                let refinement = self.parse_refinement(parts.next().unwrap())?;
                Int::new(backing, refinement).map_err(|e| self.error_at(at, e))
            }
            _ => unreachable!(),
        }
    }

    /// A static predicate: `!= 0b011`, or `< 3 || > 5`.
    fn parse_pred(&self, pairs: Pairs<'_, Rule>) -> Result<Predicate, Error> {
        self.pratt
            .map_primary(|primary| match primary.as_rule() {
                Rule::pred_compare => self.parse_pred_compare(primary),
                Rule::pred => self.parse_pred(primary.into_inner()),
                _ => unreachable!(),
            })
            .map_prefix(|_, operand| Ok(Predicate::Not(Box::new(operand?))))
            .map_infix(|left, op, right| {
                let (left, right) = (Box::new(left?), Box::new(right?));
                Ok(match op.as_rule() {
                    Rule::pred_or => Predicate::Or(left, right),
                    Rule::pred_and => Predicate::And(left, right),
                    _ => unreachable!(),
                })
            })
            .parse(pairs)
    }

    /// The value compared with a constant: `!= 0b011`, or `>= -4`.
    fn parse_pred_compare(&self, pair: Pair<'_, Rule>) -> Result<Predicate, Error> {
        let mut parts = pair.into_inner();
        let comparison = match parts.next().unwrap().as_str() {
            "==" => Comparison::Equal,
            "!=" => Comparison::NotEqual,
            "<" => Comparison::Less,
            "<=" => Comparison::LessOrEqual,
            ">" => Comparison::Greater,
            ">=" => Comparison::GreaterOrEqual,
            _ => unreachable!(),
        };
        let constant = parts.next().unwrap();
        let v = match constant.as_rule() {
            Rule::bits_lit => {
                let lit: BitsLit = constant
                    .as_str()
                    .parse()
                    .map_err(|e| self.error_at(constant.line_col(), e))?;
                i64::from(lit.value())
            }
            Rule::signed_number => self.number(&constant)?,
            _ => unreachable!(),
        };
        Ok(Predicate::Compare(comparison, v))
    }

    /// The refinement written inside a type: `31`, `0..31`, `0..32760 by 8`,
    /// or `-256..255`.
    fn parse_refinement(&self, pair: Pair<'_, Rule>) -> Result<Progression, Error> {
        let at = pair.line_col();
        let mut parts = pair.into_inner();
        let first = parts.next().unwrap();
        let (min, max, stride) = match first.as_rule() {
            Rule::number => (0, self.number(&first)?, 1),
            Rule::signed_number => {
                let min = self.number(&first)?;
                let max = self.number(&parts.next().unwrap())?;
                let stride = match parts.next() {
                    Some(stride) => self.number(&stride)?,
                    None => 1,
                };
                (min, max, stride)
            }
            _ => unreachable!(),
        };
        Progression::from_range(min, max, stride).map_err(|e| self.error_at(at, e))
    }

    fn number<T: std::str::FromStr<Err = std::num::ParseIntError>>(
        &self,
        pair: &Pair<'_, Rule>,
    ) -> Result<T, Error> {
        pair.as_str()
            .parse()
            .map_err(|e| self.error_at(pair.line_col(), format!("`{}`: {e}", pair.as_str())))
    }

    fn parse_decl_mapping(&self, pair: Pair<'_, Rule>) -> Result<DeclMapping, Error> {
        let mut inner = pair.into_inner();
        let sig = self.parse_signature(inner.next().unwrap())?;
        let clauses = self.parse_body(inner.next().unwrap())?;
        Ok(DeclMapping { sig, clauses })
    }

    fn parse_decl_extern_mapping(&self, pair: Pair<'_, Rule>) -> Result<Signature, Error> {
        self.parse_signature(pair.into_inner().next().unwrap())
    }

    fn parse_signature(&self, pair: Pair<'_, Rule>) -> Result<Signature, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let ends = Ends {
            left: self.parse_end(inner.next().unwrap())?,
            right: self.parse_end(inner.next().unwrap())?,
        };
        Ok(Signature { name, ends })
    }

    fn parse_end(&self, pair: Pair<'_, Rule>) -> Result<MappingEnd, Error> {
        let mut param = None;
        let mut total = false;
        for inner in pair.into_inner() {
            match inner.as_rule() {
                Rule::mapping_param => param = Some(self.parse_mapping_param(inner)?),
                Rule::total => total = true,
                _ => unreachable!(),
            }
        }
        Ok(MappingEnd {
            param: param.unwrap(),
            total,
        })
    }

    fn parse_body(&self, pair: Pair<'_, Rule>) -> Result<Vec<Clause>, Error> {
        pair.into_inner().map(|p| self.parse_clause(p)).collect()
    }

    fn parse_clause(&self, pair: Pair<'_, Rule>) -> Result<Clause, Error> {
        let pos = self.pos(&pair);
        let mut inner = pair.into_inner();
        let ends = Ends {
            left: self.parse_value(inner.next().unwrap())?,
            right: self.parse_value(inner.next().unwrap())?,
        };
        Ok(Positioned::new(pos, ends))
    }

    fn parse_mapping_param(&self, pair: Pair<'_, Rule>) -> Result<MappingParam, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let ty = self.parse_ty(inner.next().unwrap())?;
        Ok(MappingParam { name, ty })
    }

    fn parse_value(&self, pair: Pair<'_, Rule>) -> Result<Value, Error> {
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
            Rule::value_struct => ValueKind::Struct(self.parse_value_struct(inner)?),
            Rule::value_tuple => ValueKind::Tuple(
                inner
                    .into_inner()
                    .map(|p| self.parse_value(p))
                    .collect::<Result<_, _>>()?,
            ),
            Rule::value_default => {
                ValueKind::Default(self.parse_expr(inner.into_inner().next().unwrap()))
            }
            Rule::value_call => return self.parse_call(inner),
            Rule::value_arith => return self.parse_arith(inner),
            Rule::value_concat => return Ok(self.parse_concat(inner)),
            _ => unreachable!(),
        };
        Ok(Positioned::new(pos, kind))
    }

    /// A concatenation, as an operation applied to a tuple.
    fn parse_concat(&self, pair: Pair<'_, Rule>) -> Value {
        let pos = self.pos(&pair);
        let parts = pair
            .into_inner()
            .map(|p| Positioned::new(self.pos(&p), ValueKind::Var(self.ident(&p))))
            .collect();
        Positioned::new(
            pos,
            ValueKind::Apply(Apply {
                map: Map::Operation(Operation::Concat),
                arg: Box::new(Positioned::new(pos, ValueKind::Tuple(parts))),
            }),
        )
    }

    /// A call, as the builtin operation or declared mapping it names applied
    /// to its argument.
    fn parse_call(&self, pair: Pair<'_, Rule>) -> Result<Value, Error> {
        let pos = self.pos(&pair);
        let mut parts = pair.into_inner();
        let name = self.ident(&parts.next().unwrap());
        let arg = self.parse_value(parts.next().unwrap())?;
        let map = match bi::builtin_operation(name.as_str()) {
            Some(op) => Map::Operation(op),
            None => Map::Declared(name),
        };
        Ok(Positioned::new(
            pos,
            ValueKind::Apply(Apply {
                map,
                arg: Box::new(arg),
            }),
        ))
    }

    /// An operator, as the operation applied to its argument.
    fn parse_arith(&self, pair: Pair<'_, Rule>) -> Result<Value, Error> {
        let pos = self.pos(&pair);
        let mut parts = pair.into_inner();

        let atom = parts.next().unwrap().into_inner().next().unwrap();
        let arg = match atom.as_rule() {
            Rule::value_arith => self.parse_arith(atom)?,
            Rule::value_concat => self.parse_concat(atom),
            Rule::value_call => self.parse_call(atom)?,
            Rule::value_var => Positioned::new(self.pos(&atom), ValueKind::Var(self.ident(&atom))),
            _ => unreachable!(),
        };

        let operator = parts.next().unwrap();
        let operand = self.number(&parts.next().unwrap())?;
        let op = match operator.as_str() {
            "/" => Operation::Divide(operand),
            "-" => Operation::Subtract(operand),
            "*" => Operation::Multiply(operand),
            "+" => Operation::Offset(operand),
            _ => unreachable!(),
        };
        Ok(Positioned::new(
            pos,
            ValueKind::Apply(Apply {
                map: Map::Operation(op),
                arg: Box::new(arg),
            }),
        ))
    }

    fn parse_value_struct(&self, pair: Pair<'_, Rule>) -> Result<ValueStruct, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let fields = inner
            .map(|p| self.parse_value_field(p))
            .collect::<Result<_, _>>()?;
        Ok(ValueStruct { name, fields })
    }

    fn parse_value_field(&self, pair: Pair<'_, Rule>) -> Result<ValueField, Error> {
        let mut inner = pair.into_inner();
        let name = self.ident(&inner.next().unwrap());
        let value = inner.next().map(|p| self.parse_value(p)).transpose()?;
        Ok(ValueField { name, value })
    }

    fn parse_variant(&self, pair: Pair<'_, Rule>) -> Variant {
        let mut parts = pair.into_inner();
        Variant {
            enum_name: self.ident(&parts.next().unwrap()),
            variant: self.ident(&parts.next().unwrap()),
        }
    }

    fn parse_expr(&self, pair: Pair<'_, Rule>) -> Expr {
        let inner = pair.into_inner().next().unwrap();
        let pos = self.pos(&inner);
        let kind = match inner.as_rule() {
            Rule::expr_var => ExprKind::Var(self.ident(&inner)),
            Rule::expr_lit => ExprKind::BitsLit(
                inner
                    .as_str()
                    .parse()
                    .expect("bits_lit grammar guarantees a valid binary literal"),
            ),
            Rule::expr_variant => ExprKind::Variant(self.parse_variant(inner)),
            _ => unreachable!(),
        };
        Positioned::new(pos, kind)
    }
}
