//! Parser for assembly template notation.

use std::fmt;

use mra::spec::{Asmtemplate, AsmtemplateItem, Placeholder};

use crate::support::{Result, Shape, fail, unsupported};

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

impl<'a> Template<'a> {
    /// The template with `text` in place of each occurrence of `placeholder`.
    #[must_use]
    pub fn substitute(&self, placeholder: &Placeholder, text: &'a str) -> Self {
        Self {
            terms: self
                .terms
                .iter()
                .map(|term| term.substitute(placeholder, text))
                .collect(),
        }
    }

    /// The template with spaces absorbed into following optional groups.
    ///
    /// A template writes the space between a group and the text before it
    /// outside the braces, as in `<extend> {<amount>}`. You only actually want
    /// the space if the group is present, as in `<extend>{ <amount>}`. This
    /// method makes that transformation.
    #[must_use]
    pub fn with_spaces_in_groups(&self) -> Self {
        let mut terms = Vec::new();
        for term in &self.terms {
            match term {
                Term::Optional(group) => {
                    let mut group = group.with_spaces_in_groups();

                    // Move the spaces ending the text before the group into it.
                    if let Some(Term::Text(text)) = terms.last_mut()
                        && text.ends_with(' ')
                    {
                        *text = (*text).trim_end_matches(' ');
                        if text.is_empty() {
                            terms.pop();
                        }
                        group.terms.insert(0, Term::Text(" "));
                    }
                    terms.push(Term::Optional(group));
                }
                Term::Alternation(choices) => terms.push(Term::Alternation(
                    choices.iter().map(Self::with_spaces_in_groups).collect(),
                )),
                Term::Text(text) => terms.push(Term::Text(text)),
                Term::Placeholder(placeholder) => terms.push(Term::Placeholder(placeholder)),
            }
        }
        Self { terms }
    }

    /// The template's text, or `None` where a term is not literal text.
    pub fn literal_text(&self) -> Option<String> {
        let mut text = String::new();
        for term in &self.terms {
            let Term::Text(literal) = term else {
                return None;
            };
            text.push_str(literal);
        }
        Some(text)
    }
}

impl<'a> Term<'a> {
    /// The term with `text` in place of each occurrence of `placeholder`.
    fn substitute(&self, placeholder: &Placeholder, text: &'a str) -> Self {
        match self {
            Self::Placeholder(found) if *found == placeholder => Self::Text(text),
            Self::Text(literal) => Self::Text(literal),
            Self::Placeholder(found) => Self::Placeholder(found),
            Self::Optional(group) => Self::Optional(group.substitute(placeholder, text)),
            Self::Alternation(choices) => Self::Alternation(
                choices
                    .iter()
                    .map(|choice| choice.substitute(placeholder, text))
                    .collect(),
            ),
        }
    }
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
pub fn parse(template: &Asmtemplate) -> Result<Template<'_>> {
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
    fn text(&mut self, text: &'a str) -> Result<()> {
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
    fn finish(self) -> Result<Template<'a>> {
        match self.open.last() {
            None => Ok(self.template),
            Some(Group::Optional(_)) => fail!("brace left open"),
            Some(Group::Alternation(_)) => fail!("parenthesis left open"),
        }
    }
}
