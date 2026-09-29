//! Parser for assembly template notation.

use std::fmt;

use mra::spec::{Asmtemplate, AsmtemplateItem, Placeholder};

use crate::support::{Error, Shape, fail, unsupported};

/// An MRA assembly template.
///
/// Assembly templates in the MRA are a simple grammar, containing placeholders
/// `<...>`, optional groups `{...}` and alternations `(...|...)`. This
/// representation explicitly captures that structure as [`Term`]s.
#[derive(Default)]
pub struct Template<'a> {
    pub terms: Vec<Term<'a>>,
}

/// A term of an MRA assembly template.
pub enum Term<'a> {
    /// Literal text.
    Text(&'a str),
    /// A placeholder for an operand, such as `<Xd|SP>`.
    Placeholder(&'a Placeholder),
    /// Optional content.
    Optional(Template<'a>),
    /// Choice between alternatives.
    Alternation(Vec<Template<'a>>),
}

/// Render the template as it appears in the MRA.
impl fmt::Display for Template<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for term in &self.terms {
            write!(f, "{term}")?;
        }
        Ok(())
    }
}

/// Render the term as it appears in an MRA assembly template.
impl fmt::Display for Term<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Placeholder(placeholder) => write!(f, "{}", placeholder.notation),
            Self::Optional(template) => write!(f, "{{{template}}}"),
            Self::Alternation(choices) => {
                f.write_str("(")?;
                for (index, choice) in choices.iter().enumerate() {
                    if index > 0 {
                        f.write_str("|")?;
                    }
                    write!(f, "{choice}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// EBNF-like debug representation of the template.
impl fmt::Debug for Template<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, term) in self.terms.iter().enumerate() {
            if index > 0 {
                f.write_str(" ")?;
            }
            write!(f, "{term:?}")?;
        }
        Ok(())
    }
}

/// EBNF-like debug representation of the template term.
impl fmt::Debug for Term<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => write!(f, "{text:?}"),
            Self::Placeholder(placeholder) => write!(f, "{}", placeholder.notation),
            Self::Optional(template) => write!(f, "[{template:?}]"),
            Self::Alternation(choices) => {
                f.write_str("(")?;
                for (index, choice) in choices.iter().enumerate() {
                    if index > 0 {
                        f.write_str(" | ")?;
                    }
                    write!(f, "{choice:?}")?;
                }
                f.write_str(")")
            }
        }
    }
}

/// Parse an MRA assembly template into a structured representation.
///
/// For example, in `PRFM  (<prfop>|#<imm5>), [<Xn|SP>{, #<pimm>}]` the
/// parentheses hold a choice between `<prfop>` and `#<imm5>`, and the
/// braces the optional `, #<pimm>`. Braces set off by spaces are a
/// register list's, and stay text, as in `LD1  { <Vt>.<T> }, [<Xn|SP>]`.
pub fn parse(template: &Asmtemplate) -> Result<Template<'_>, Error> {
    let mut parser = Parser::default();
    for item in &template.items {
        match item {
            AsmtemplateItem::Text(text) => parser.text(text)?,
            AsmtemplateItem::Placeholder(placeholder) => {
                parser.push(Term::Placeholder(placeholder));
            }
        }
    }
    parser.finish()
}

/// A token of a text run.
enum Token<'a> {
    Text(&'a str),
    /// `{`, opening an optional group.
    OpenOptional,
    /// `}`, closing an optional group.
    CloseOptional,
    /// `(`, opening an alternation.
    OpenAlternation,
    /// `|`, between an alternation's choices.
    Bar,
    /// `)`, closing an alternation.
    CloseAlternation,
}

/// Split a text run into tokens.
fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut start = 0;
    for (at, c) in text.char_indices() {
        let token = match c {
            // A brace set off by a space belongs to a register list, and is
            // written literally.
            '{' if text[at + 1..].starts_with(' ') => continue,
            '}' if text[..at].ends_with(' ') => continue,
            '{' => Token::OpenOptional,
            '}' => Token::CloseOptional,
            '(' => Token::OpenAlternation,
            '|' => Token::Bar,
            ')' => Token::CloseAlternation,
            _ => continue,
        };
        if start < at {
            tokens.push(Token::Text(&text[start..at]));
        }
        tokens.push(token);
        start = at + 1;
    }
    if start < text.len() {
        tokens.push(Token::Text(&text[start..]));
    }
    tokens
}

/// Parser for an MRA assembly template.
#[derive(Default)]
struct Parser<'a> {
    /// The template outside any group.
    template: Template<'a>,
    /// The groups still open, innermost last.
    open: Vec<Group<'a>>,
}

/// A group the parse has opened and not yet closed.
enum Group<'a> {
    Optional(Template<'a>),
    /// The choices of an alternation, the last still being read.
    Alternation(Vec<Template<'a>>),
}

impl<'a> Parser<'a> {
    /// Read a text run, whose delimiters open and close groups.
    fn text(&mut self, text: &'a str) -> Result<(), Error> {
        if text.is_empty() {
            unsupported!(
                Shape::BlankText,
                "a text run of only whitespace, left blank by XML parsing"
            );
        }
        for token in tokens(text) {
            match token {
                Token::Text(text) => self.push(Term::Text(text)),
                Token::OpenOptional => self.open.push(Group::Optional(Template::default())),
                Token::CloseOptional => {
                    let Some(Group::Optional(template)) = self.open.pop() else {
                        fail!("closing brace with no optional group open, in `{text}`");
                    };
                    self.push(Term::Optional(template));
                }
                Token::OpenAlternation => {
                    self.open
                        .push(Group::Alternation(vec![Template::default()]));
                }
                Token::Bar => match self.open.last_mut() {
                    Some(Group::Alternation(choices)) => choices.push(Template::default()),
                    Some(Group::Optional(_)) => {
                        unsupported!(Shape::BracedChoice, "bar in braces, in `{text}`");
                    }
                    _ => fail!("bar with no alternation open, in `{text}`"),
                },
                Token::CloseAlternation => {
                    let Some(Group::Alternation(choices)) = self.open.pop() else {
                        fail!("closing parenthesis with no alternation open, in `{text}`");
                    };
                    if choices.len() < 2 {
                        fail!("parentheses with no bar, in `{text}`");
                    }
                    self.push(Term::Alternation(choices));
                }
            }
        }
        Ok(())
    }

    /// Add a term to the innermost open group, or to the template.
    fn push(&mut self, term: Term<'a>) {
        let template = match self.open.last_mut() {
            None => &mut self.template,
            Some(Group::Optional(template)) => template,
            Some(Group::Alternation(choices)) => {
                choices.last_mut().expect("an alternation has a choice")
            }
        };
        template.terms.push(term);
    }

    /// The template, once every item is read.
    fn finish(self) -> Result<Template<'a>, Error> {
        match self.open.last() {
            None => Ok(self.template),
            Some(Group::Optional(_)) => fail!("brace left open"),
            Some(Group::Alternation(_)) => fail!("parenthesis left open"),
        }
    }
}
