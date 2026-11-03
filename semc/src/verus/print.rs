//! Printing the syntax tree as Verus source.

// Apply strict enum matching to ensure all nodes are printed.
#![deny(clippy::wildcard_enum_match_arm)]

use std::fmt::{self, Display};

use crate::verus::{
    Block, Else, Expr, ExprAsserted, ExprIf, ExprMethodCall, ExprStruct, File, FnArg, Item,
    ItemEnum, ItemFn, Lit, Pat, Path, Type, Use,
};

const INDENT: &str = "    ";

/// Verus prelude import, which provides the `verus!` macro.
const VSTD_PRELUDE: &str = "vstd::prelude::*";

impl Display for File {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).file(self)
    }
}

impl Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        Printer::new(f).expr(self)
    }
}

struct Printer<W> {
    out: W,
    depth: usize,
    /// Whether a section of the file has been written.
    section_written: bool,
}

impl<W: fmt::Write> Printer<W> {
    fn new(out: W) -> Self {
        Printer {
            out,
            depth: 0,
            section_written: false,
        }
    }

    /// A blank line between sections.
    fn blank_line(&mut self) -> fmt::Result {
        self.out.write_char('\n')
    }

    /// Open the next section of a file, separating it from the one before.
    fn begin_section(&mut self) -> fmt::Result {
        if self.section_written {
            self.blank_line()?;
        }
        self.section_written = true;
        Ok(())
    }

    /// Break the line and indent to the current depth.
    fn newline(&mut self) -> fmt::Result {
        self.out.write_char('\n')?;
        for _ in 0..self.depth {
            self.out.write_str(INDENT)?;
        }
        Ok(())
    }

    /// Several items, each written by `write`, with `separator` between them.
    fn separated<T>(
        &mut self,
        items: &[T],
        separator: &str,
        mut write: impl FnMut(&mut Self, &T) -> fmt::Result,
    ) -> fmt::Result {
        for (index, item) in items.iter().enumerate() {
            if index > 0 {
                self.out.write_str(separator)?;
            }
            write(self, item)?;
        }
        Ok(())
    }

    /// Several items in parentheses, separated by commas.
    fn tuple<T>(
        &mut self,
        items: &[T],
        write: impl FnMut(&mut Self, &T) -> fmt::Result,
    ) -> fmt::Result {
        self.out.write_char('(')?;
        self.separated(items, ", ", write)?;
        // A trailing comma is what tells one item from a parenthesised value.
        if items.len() == 1 {
            self.out.write_char(',')?;
        }
        self.out.write_char(')')
    }

    /// Documentation lines, each opened by its marker.
    fn doc(&mut self, lines: &[String], kind: Doc) -> fmt::Result {
        for line in lines {
            // An empty line takes no trailing space after the marker.
            if line.is_empty() {
                writeln!(self.out, "{}", kind.marker())?;
            } else {
                writeln!(self.out, "{} {line}", kind.marker())?;
            }
        }
        Ok(())
    }

    fn file(&mut self, file: &File) -> fmt::Result {
        if !file.doc.is_empty() {
            self.begin_section()?;
            self.doc(&file.doc, Doc::Inner)?;
        }
        if !file.mods.is_empty() {
            self.begin_section()?;
            for name in &file.mods {
                writeln!(self.out, "pub mod {name};")?;
            }
        }
        if !file.items.is_empty() {
            // The `verus!` block below requires the Verus prelude.
            self.begin_section()?;
            writeln!(self.out, "use {VSTD_PRELUDE};")?;
        }
        if !file.uses.is_empty() {
            self.begin_section()?;
            for import in &file.uses {
                self.import(import)?;
            }
        }
        // A file with no items opens no block.
        if file.items.is_empty() {
            return Ok(());
        }
        self.begin_section()?;
        self.out.write_str("verus! {\n")?;
        for (index, item) in file.items.iter().enumerate() {
            if index > 0 {
                self.blank_line()?;
            }
            self.item(item)?;
        }
        self.out.write_str("} // verus!\n")
    }

    fn import(&mut self, import: &Use) -> fmt::Result {
        if import.ghost {
            writeln!(self.out, "#[cfg(verus_keep_ghost)]")?;
        }
        writeln!(self.out, "use {};", import.path)
    }

    fn item(&mut self, item: &Item) -> fmt::Result {
        match item {
            Item::Enum(node) => self.item_enum(node),
            Item::Fn(node) => self.item_fn(node),
        }
    }

    fn item_enum(&mut self, node: &ItemEnum) -> fmt::Result {
        self.doc(&node.doc, Doc::Outer)?;
        write!(self.out, "pub ghost enum {} {{ ", node.ident)?;
        self.separated(&node.variants, ", ", |printer, variant| {
            printer.out.write_str(variant)
        })?;
        self.out.write_str(" }\n")
    }

    fn item_fn(&mut self, node: &ItemFn) -> fmt::Result {
        self.doc(&node.doc, Doc::Outer)?;
        write!(self.out, "pub open spec fn {}(", node.ident)?;
        self.separated(&node.inputs, ", ", Printer::input)?;
        self.out.write_str(") -> ")?;
        self.ty(&node.output)?;
        self.out.write_char(' ')?;
        self.block(&node.body)?;
        self.out.write_char('\n')
    }

    fn input(&mut self, input: &FnArg) -> fmt::Result {
        write!(self.out, "{}: ", input.ident)?;
        self.ty(&input.ty)
    }

    fn ty(&mut self, ty: &Type) -> fmt::Result {
        match ty {
            Type::Int => self.out.write_str("int"),
            Type::Nat => self.out.write_str("nat"),
            Type::Bool => self.out.write_str("bool"),
            Type::Path(path) => self.path(path, PathKind::Type),
            Type::Infer => self.out.write_char('_'),
        }
    }

    fn path(&mut self, path: &Path, kind: PathKind) -> fmt::Result {
        self.separated(&path.segments, "::", |printer, segment| {
            printer.out.write_str(&segment.ident)?;
            if segment.generics.is_empty() {
                return Ok(());
            }
            printer.out.write_str(kind.opening())?;
            printer.separated(&segment.generics, ", ", |printer, generic| {
                write!(printer.out, "{generic}")
            })?;
            printer.out.write_char('>')
        })
    }

    fn pat(&mut self, pat: &Pat) -> fmt::Result {
        match pat {
            Pat::Ident(ident) => self.out.write_str(ident),
            Pat::Wild => self.out.write_char('_'),
            Pat::Tuple(pats) => self.tuple(pats, Printer::pat),
        }
    }

    fn block(&mut self, block: &Block) -> fmt::Result {
        self.out.write_char('{')?;
        self.depth += 1;
        for local in &block.locals {
            self.newline()?;
            self.out.write_str("let ")?;
            self.pat(&local.pat)?;
            self.out.write_str(" = ")?;
            self.expr(&local.value)?;
            self.out.write_char(';')?;
        }
        self.newline()?;
        self.expr(&block.tail)?;
        self.depth -= 1;
        self.newline()?;
        self.out.write_char('}')
    }

    fn expr(&mut self, expr: &Expr) -> fmt::Result {
        match expr {
            Expr::Lit(lit) => self.lit(lit),
            Expr::Path(path) => self.path(path, PathKind::Expr),
            Expr::Call(node) => {
                self.path(&node.func, PathKind::Expr)?;
                self.args(&node.args)
            }
            Expr::MethodCall(node) => self.method_call(node),
            Expr::Field(node) => {
                self.operand(&node.base)?;
                write!(self.out, ".{}", node.member)
            }
            Expr::Unary(node) => {
                self.out.write_str(node.op.token())?;
                self.operand(&node.expr)
            }
            Expr::Binary(node) => {
                self.operand(&node.left)?;
                write!(self.out, " {} ", node.op.token())?;
                self.operand(&node.right)
            }
            Expr::Cast(node) => {
                self.operand(&node.expr)?;
                self.out.write_str(" as ")?;
                self.ty(&node.ty)
            }
            Expr::If(node) => self.conditional(node),
            Expr::Tuple(elems) => self.tuple(elems, Printer::expr),
            Expr::Struct(node) => self.struct_literal(node),
            Expr::Asserted(node) => self.asserted(node),
            Expr::Arbitrary(ty) => {
                self.out.write_str("arbitrary::<")?;
                self.ty(ty)?;
                self.out.write_str(">()")
            }
        }
    }

    /// An operand, with parentheses if necessary.
    fn operand(&mut self, expr: &Expr) -> fmt::Result {
        match expr {
            // Expressions that need parentheses as operands.
            //
            // Without them `x * (a + b)` prints as `x * a + b`, and
            // `if x == (P { n }) { .. }` prints as `if x == P { n } { .. }`,
            // whose first brace is read as the conditional's block.
            Expr::Unary(_) | Expr::Binary(_) | Expr::Cast(_) | Expr::If(_) | Expr::Struct(_) => {
                self.out.write_char('(')?;
                self.expr(expr)?;
                self.out.write_char(')')
            }
            // Expressions that stand alone as operands.
            Expr::Lit(_)
            | Expr::Path(_)
            | Expr::Call(_)
            | Expr::MethodCall(_)
            | Expr::Field(_)
            | Expr::Tuple(_)
            | Expr::Asserted(_)
            | Expr::Arbitrary(_) => self.expr(expr),
        }
    }

    fn method_call(&mut self, node: &ExprMethodCall) -> fmt::Result {
        self.operand(&node.receiver)?;
        write!(self.out, ".{}", node.method)?;
        if !node.generics.is_empty() {
            self.out.write_str("::<")?;
            self.separated(&node.generics, ", ", |printer, generic| {
                write!(printer.out, "{generic}")
            })?;
            self.out.write_char('>')?;
        }
        self.args(&node.args)
    }

    fn args(&mut self, args: &[Expr]) -> fmt::Result {
        self.out.write_char('(')?;
        self.separated(args, ", ", Printer::expr)?;
        self.out.write_char(')')
    }

    fn conditional(&mut self, node: &ExprIf) -> fmt::Result {
        self.out.write_str("if ")?;
        self.expr(&node.cond)?;
        self.out.write_char(' ')?;
        self.block(&node.then_branch)?;
        self.out.write_str(" else ")?;
        match node.else_branch.as_ref() {
            Else::Block(block) => self.block(block),
            Else::If(node) => self.conditional(node),
        }
    }

    fn struct_literal(&mut self, node: &ExprStruct) -> fmt::Result {
        self.path(&node.path, PathKind::Expr)?;
        self.out.write_str(" { ")?;
        self.separated(&node.fields, ", ", |printer, field| {
            printer.out.write_str(&field.member)?;
            let Some(value) = &field.value else {
                return Ok(());
            };
            printer.out.write_str(": ")?;
            printer.expr(value)
        })?;
        if let Some(rest) = &node.rest {
            if !node.fields.is_empty() {
                self.out.write_str(", ")?;
            }
            self.out.write_str("..")?;
            self.expr(rest)?;
        }
        self.out.write_str(" }")
    }

    fn asserted(&mut self, node: &ExprAsserted) -> fmt::Result {
        self.out.write_str("asserted(")?;
        self.expr(&node.holds)?;
        self.out.write_str(", ")?;
        self.expr(&node.value)?;
        self.out.write_char(')')
    }

    fn lit(&mut self, lit: &Lit) -> fmt::Result {
        match lit {
            Lit::Int(node) => write!(self.out, "{}", node.value),
            Lit::Bool(true) => self.out.write_str("true"),
            Lit::Bool(false) => self.out.write_str("false"),
        }
    }
}

/// Where a path appears, which decides how its generic arguments are written.
#[derive(Clone, Copy)]
enum PathKind {
    /// `Bits<32>`
    Type,
    /// `Bits::<32>`
    Expr,
}

impl PathKind {
    fn opening(self) -> &'static str {
        match self {
            PathKind::Type => "<",
            PathKind::Expr => "::<",
        }
    }
}

/// The kind of documentation comment a line opens.
#[derive(Clone, Copy)]
enum Doc {
    /// `//!`
    Inner,
    /// `///`
    Outer,
}

impl Doc {
    fn marker(self) -> &'static str {
        match self {
            Doc::Inner => "//!",
            Doc::Outer => "///",
        }
    }
}
