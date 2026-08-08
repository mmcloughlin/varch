//! Process schema prose documentation into rustdoc format.

use std::collections::HashMap;

use anyhow::{Context, Result, format_err};
use pulldown_cmark::{CodeBlockKind, CowStr, Event, Options, Parser, Tag};
use pulldown_cmark_to_cmark::cmark;

use crate::schema::Mapping;

/// Format `doc` lines as a block of `{indent}/// ...` rustdoc comments.
pub fn format_doc(doc: &[String], indent: &str, linker: &Linker) -> Result<String> {
    // Admonition rewrite and Markdown round-trip run first; the parser
    // treats `$(...)` as plain text, which round-trips cleanly. Linking
    // happens last so the emitted intra-doc links don't get escaped by
    // the CommonMark serializer.
    let joined = doc.join("\n");
    let admonition_out = preprocess_admonitions(&joined);
    let rewritten = markdown_pass(&admonition_out)?;
    let linked = linker.link(&rewritten)?;
    let mut out = String::new();
    for line in linked.lines() {
        if line.is_empty() {
            out.push_str(indent);
            out.push_str("///\n");
        } else {
            out.push_str(indent);
            out.push_str("/// ");
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Resolves ARM schema cross-references (`$(...)`) to rustdoc intra-doc
/// links using a lookup from dotted schema path to Rust type mapping.
#[derive(Debug)]
pub struct Linker<'a> {
    schemas: &'a HashMap<String, Mapping>,
}

impl<'a> Linker<'a> {
    pub fn new(schemas: &'a HashMap<String, Mapping>) -> Self {
        Self { schemas }
    }

    pub fn link(&self, text: &str) -> Result<String> {
        let segments = parse(text)?;
        self.render(&segments)
    }

    fn render(&self, segments: &[Segment<'_>]) -> Result<String> {
        let mut out = String::new();
        for seg in segments {
            match seg {
                Segment::Text(t) => out.push_str(t),
                Segment::Ref(r) => out.push_str(&self.render_ref(r)?),
            }
        }
        Ok(out)
    }

    fn render_ref(&self, r: &DocRef<'_>) -> Result<String> {
        let display = match r.display {
            DisplayMode::Dotted => r.body,
            DisplayMode::LastSegment => r.body.rsplit('.').next().unwrap_or(r.body),
        };
        if r.trailing_dot {
            // Module reference; flat-module world has no type target.
            return Ok(format!("`{display}`"));
        }
        let mapping = self
            .schemas
            .get(r.body)
            .ok_or_else(|| format_err!("unknown schema `{}`", r.body))?;
        Ok(match mapping {
            Mapping::TypeName(rust_name) if rust_name == display => format!("[`{display}`]"),
            Mapping::TypeName(rust_name) => format!("[`{display}`]({rust_name})"),
            Mapping::NotGenerated => format!("`{display}`"),
        })
    }
}

#[derive(Debug)]
enum Segment<'a> {
    Text(&'a str),
    Ref(DocRef<'a>),
}

#[derive(Debug)]
struct DocRef<'a> {
    display: DisplayMode,
    body: &'a str,
    trailing_dot: bool,
}

#[derive(Debug)]
enum DisplayMode {
    Dotted,
    LastSegment,
}

fn parse(text: &str) -> Result<Vec<Segment<'_>>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("$(") {
        if !before.is_empty() {
            out.push(Segment::Text(before));
        }
        let (inner, tail) = after
            .split_once(')')
            .ok_or_else(|| format_err!("unclosed `$(` in doc text"))?;
        out.push(Segment::Ref(parse_ref(inner)));
        rest = tail;
    }
    if !rest.is_empty() {
        out.push(Segment::Text(rest));
    }
    Ok(out)
}

fn parse_ref(inner: &str) -> DocRef<'_> {
    let (display, body) = match inner.strip_prefix('~') {
        Some(rest) => (DisplayMode::LastSegment, rest),
        None => (DisplayMode::Dotted, inner),
    };
    let (body, trailing_dot) = match body.strip_suffix('.') {
        Some(head) => (head, true),
        None => (body, false),
    };
    DocRef {
        display,
        body,
        trailing_dot,
    }
}

/// Rewrite Python-Markdown admonitions (`!!! kind` + 4-space-indented body)
/// as CommonMark blockquotes prefixed with a bold `**Kind:**` label.
fn preprocess_admonitions(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];
        if let Some(kind) = admonition_start(line) {
            out.push(format!("> **{}:**", title_case(kind)));
            i += 1;
            while i < lines.len() {
                let cont = lines[i];
                if let Some(body) = cont.strip_prefix("    ") {
                    out.push(format!("> {body}"));
                    i += 1;
                } else if cont.trim().is_empty() {
                    out.push(">".to_string());
                    i += 1;
                } else {
                    break;
                }
            }
        } else {
            out.push(line.to_string());
            i += 1;
        }
    }
    out.join("\n")
}

fn admonition_start(line: &str) -> Option<&str> {
    let rest = line.trim_start().strip_prefix("!!! ")?;
    rest.split_whitespace().next()
}

fn title_case(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => {
            first.to_ascii_uppercase().to_string() + c.as_str().to_ascii_lowercase().as_str()
        }
        None => String::new(),
    }
}

/// Round-trip `text` through pulldown-cmark, rewriting fenced code blocks
/// with an empty info string to `text` so rustdoc does not treat them as
/// Rust (no doctest, no syntax-highlight attempt).
fn markdown_pass(text: &str) -> Result<String> {
    let parser = Parser::new_ext(text, Options::empty());
    let rewritten = parser.map(|e| match e {
        Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(info))) if info.is_empty() => {
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(CowStr::Borrowed(
                "text",
            ))))
        }
        other => other,
    });
    let mut out = String::with_capacity(text.len());
    cmark(rewritten, &mut out).context("re-emit Markdown")?;
    Ok(out)
}
