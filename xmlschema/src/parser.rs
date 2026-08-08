use std::{borrow::Cow, collections::HashSet, io::BufRead, path::Path};

use anyhow::{Result, bail, format_err};
use quick_xml::{
    Reader,
    escape::resolve_xml_entity,
    events::{BytesEnd, BytesRef, BytesStart, Event},
};

use crate::{
    profile::Profile,
    vecmap::{Keyed, VecMap},
};

#[derive(Debug)]
pub struct Parser {
    profile: Profile,
    stack: Vec<Element>,
}

impl Parser {
    pub fn new() -> Self {
        Self {
            profile: Profile::new(),
            stack: Vec::new(),
        }
    }

    pub fn profile(&self) -> &Profile {
        &self.profile
    }

    pub fn parse_file<P: AsRef<Path>>(&mut self, path: P) -> Result<()> {
        let mut reader = Reader::from_file(path)?;
        self.parse_reader(&mut reader)
    }

    pub fn parse_str(&mut self, s: &str) -> Result<()> {
        let mut reader = Reader::from_str(s);
        self.parse_reader(&mut reader)
    }

    fn parse_reader<R: BufRead>(&mut self, reader: &mut Reader<R>) -> Result<()> {
        let config = reader.config_mut();
        config.enable_all_checks(true);
        config.trim_text(true);
        config.expand_empty_elements = true;

        let mut buf = Vec::new();
        let mut text = String::new();
        loop {
            let event = reader.read_event_into(&mut buf)?;
            log::trace!("xml event: {event:?}");

            // Classify into text or structural.
            let node = match event {
                Event::Text(t) => Node::Text(t.decode()?),
                Event::CData(c) => Node::Text(c.decode()?),
                Event::GeneralRef(r) => Node::Text(resolve_reference(&r)?),
                Event::Start(s) => Node::Structural(Structural::Start(s)),
                Event::End(e) => Node::Structural(Structural::End(e)),
                Event::Eof => Node::Structural(Structural::Eof),
                Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Comment(_) => {
                    Node::Structural(Structural::Ignore)
                }
                Event::Empty(_) => unreachable!("empty elements should be expanded"),
            };

            match node {
                // Text events are merged into a single run.
                Node::Text(s) => text.push_str(&s),

                // Structural events trigger handling of pending text.
                Node::Structural(structural) => {
                    if !text.is_empty() {
                        self.text(&text)?;
                        text.clear();
                    }
                    match structural {
                        Structural::Start(start) => self.start(&start)?,
                        Structural::End(end) => self.end(&end)?,
                        Structural::Eof => break,
                        Structural::Ignore => {}
                    }
                }
            }
        }

        Ok(())
    }

    fn start(&mut self, start: &BytesStart) -> Result<()> {
        let name = std::str::from_utf8(start.local_name().into_inner())?;

        // Record child attributes for the parent, if any.
        if let Some(parent) = self.stack.last_mut() {
            parent.add_child(name);
        }

        // Record attributes of this tag.
        let tag = self.profile.tags.get_or_insert_mut(name.to_string());
        for attribute in start.attributes() {
            let attribute = attribute?;
            let key = std::str::from_utf8(attribute.key.into_inner())?;
            let value = std::str::from_utf8(&attribute.value)?;

            let attr = tag.attrs.get_or_insert_mut(key.to_string());
            attr.values.add(value);
        }

        // Push onto stack.
        self.stack.push(Element::new(name.to_string()));

        Ok(())
    }

    fn end(&mut self, end: &BytesEnd) -> Result<()> {
        // Pop stack, and validate expected nesting.
        let element = self.stack.pop().ok_or(format_err!("empty stack"))?;

        let name = std::str::from_utf8(end.local_name().into_inner())?;
        if element.tag != name {
            bail!("mismatched tags: {name}");
        }

        // Update child counts.
        let tag = self.profile.tags.get_or_insert_mut(name.to_string());
        let mut seen = HashSet::new();
        for child in element.children.iter() {
            let tag_child = tag.children.get_or_insert_mut(child.name.clone());
            seen.insert(child.name.clone());

            // If we have seen the tag before, but not this child, then we
            // missed an implicit zero count before.
            if tag.count > 0 && tag_child.count == 0 {
                tag_child.min = 0;
            }

            // Update the child statistics.
            tag_child.count += child.count;
            tag_child.min = tag_child.min.min(child.count);
            tag_child.max = tag_child.max.max(child.count);

            // Run counts: if more than one run of this child appears in the
            // parent, it is not grouped.
            if child.runs > 1 {
                tag_child.grouped = false;
            }
        }

        for tag_child in tag.children.iter_mut() {
            if !seen.contains(&tag_child.name) {
                tag_child.min = 0;
            }
        }

        // Update tag count.
        tag.count += 1;

        Ok(())
    }

    fn text(&mut self, text: &str) -> Result<()> {
        // Lookup parent element. We do see chardata before any element has started,
        // so it is not an error if there is none.
        let Some(parent) = self.stack.last_mut() else {
            return Ok(());
        };

        // Record the text value.
        let tag = self.profile.tags.get_or_insert_mut(parent.tag.clone());
        tag.text.add(text);

        Ok(())
    }
}

/// Resolve a character or entity reference to its replacement text.
fn resolve_reference(reference: &BytesRef) -> Result<Cow<'static, str>> {
    if let Some(c) = reference.resolve_char_ref()? {
        return Ok(Cow::Owned(c.to_string()));
    }
    let name = std::str::from_utf8(reference)?;
    let text =
        resolve_xml_entity(name).ok_or_else(|| format_err!("unrecognized entity: &{name};"))?;
    Ok(Cow::Borrowed(text))
}

/// A classified parse event: character data, or a structural event.
enum Node<'a> {
    Text(Cow<'a, str>),
    Structural(Structural<'a>),
}

/// A structural XML event.
enum Structural<'a> {
    /// Opening tag of an element.
    Start(BytesStart<'a>),
    /// Closing tag of an element.
    End(BytesEnd<'a>),
    /// End of input.
    Eof,
    /// Markup with no bearing on the schema, e.g. a declaration, processing
    /// instruction, doctype, or comment.
    Ignore,
}

#[derive(Debug)]
struct Element {
    tag: String,
    children: VecMap<Child>,
    last: String,
}

impl Element {
    fn new(tag: String) -> Self {
        Self {
            tag,
            children: VecMap::new(),
            last: String::new(),
        }
    }

    fn add_child(&mut self, tag: &str) {
        let child = self.children.get_or_insert_mut(tag.to_string());
        child.count += 1;

        // Update runs status, if this is the start of a run.
        if tag != self.last {
            child.runs += 1;
            self.last = tag.to_string();
        }
    }
}

#[derive(Debug, Clone)]
struct Child {
    name: String,
    count: usize,
    runs: usize,
}

impl Keyed for Child {
    type Key = String;

    fn with_key(name: String) -> Self {
        Child {
            name,
            count: 0,
            runs: 0,
        }
    }

    fn key(&self) -> &String {
        &self.name
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_child_counts() {
        let cases = vec![
            // Basic case: child present in all occurences.
            vec![2, 3, 4],
            // Child missing in first occurence.
            vec![0, 1, 2],
            // Child missing in last occurence.
            vec![1, 2, 0],
            // Child missing in middle occurence.
            vec![1, 0, 2],
        ];

        for counts in &cases {
            // Build input XML: create <p> tags with <c> children of the given counts.
            let mut s = String::new();
            for n in counts {
                s += "<p>";
                s += &"<c />".repeat(*n);
                s += "</p>";
            }
            println!("xml = {s}");

            // Parse.
            let profile = parse_str(&s);

            // Check counts.
            let p = profile.tags.get(&"p".to_string()).unwrap();
            let c = p.children.get(&"c".to_string()).unwrap();
            assert_eq!(c.count, counts.iter().sum());
            assert_eq!(c.min, *counts.iter().min().unwrap());
            assert_eq!(c.max, *counts.iter().max().unwrap());
        }
    }

    #[test]
    fn test_grouped() {
        // Parent tag <p> with two runs of <a> tags and one of <b> tags.
        let profile = parse_str("<p> <a/><a/> <b/><b/> <a/> </p>");
        let p = profile.tags.get(&"p".to_string()).unwrap();

        // Expect <a> is not grouped.
        let a = p.children.get(&"a".to_string()).unwrap();
        assert!(!a.grouped);

        // Expect <b> is grouped.
        let b = p.children.get(&"b".to_string()).unwrap();
        assert!(b.grouped);
    }

    #[test]
    fn test_entity_run_is_one_text() {
        // An entity reference splits the content into Text + GeneralRef + Text on
        // quick-xml 0.40; the parser must merge them back into a single text run so
        // the inferred stats match a plain text node.
        let profile = parse_str("<t>prefix &lt; suffix</t>");
        let t = profile.tags.get(&"t".to_string()).unwrap();
        assert_eq!(t.text.count, 1);
        assert!(!t.text.is_whitespace());
        assert!(!t.text.is_integer());
    }

    #[test]
    fn test_entity_only_text() {
        // Content consisting solely of an entity reference is one non-whitespace run.
        let profile = parse_str("<t>&amp;</t>");
        let t = profile.tags.get(&"t".to_string()).unwrap();
        assert_eq!(t.text.count, 1);
        assert!(!t.text.is_whitespace());
    }

    #[test]
    fn test_char_ref() {
        // Character references are numeric, so they resolve through a different
        // path than the named entities the XML specification predefines.
        for xml in ["<t>&#174;</t>", "<t>&#xAE;</t>"] {
            let profile = parse_str(xml);
            let t = profile.tags.get(&"t".to_string()).unwrap();
            assert_eq!(t.text.count, 1);
            assert!(!t.text.is_whitespace());
        }
    }

    #[test]
    fn test_unrecognized_entity() {
        // An entity the parser cannot resolve is an error, not silent loss.
        let mut parser = Parser::new();
        let err = parser.parse_str("<t>&nosuch;</t>").unwrap_err();
        assert!(err.to_string().contains("nosuch"));
    }

    fn parse_str(s: &str) -> Profile {
        let mut parser = Parser::new();
        parser.parse_str(s).unwrap();
        parser.profile().clone()
    }
}
