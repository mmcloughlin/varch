use std::{collections::HashSet, io::BufRead, path::Path};

use anyhow::{Result, bail, format_err};
use quick_xml::{
    Reader,
    events::{BytesEnd, BytesStart, BytesText, Event},
};

use crate::{
    profile::Profile,
    vecmap::{Keyed, VecMap},
};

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
        loop {
            let event = reader.read_event_into(&mut buf)?;
            log::trace!("xml event: {:?}", event);
            match event {
                Event::Eof => break,
                Event::Start(start) => self.start(&start)?,
                Event::End(end) => self.end(&end)?,
                Event::Text(text) => self.text(&text)?,
                Event::CData(cdata) => self.text(&cdata.escape()?)?,
                Event::Empty(_) => unreachable!("empty elements should be expanded"),
                Event::Decl(_) | Event::PI(_) | Event::DocType(_) | Event::Comment(_) => {}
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

    fn text(&mut self, text: &BytesText) -> Result<()> {
        // Lookup parent element. We do see chardata before any element has started,
        // so it is not an error if there is none.
        let Some(parent) = self.stack.last_mut() else {
            return Ok(());
        };

        // Record the text value.
        let tag = self.profile.tags.get_or_insert_mut(parent.tag.clone());
        let text = std::str::from_utf8(text)?;
        tag.text.add(text);

        Ok(())
    }
}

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

    fn parse_str(s: &str) -> Profile {
        let mut parser = Parser::new();
        parser.parse_str(s).unwrap();
        parser.profile().clone()
    }
}
