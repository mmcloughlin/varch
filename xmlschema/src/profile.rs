use crate::vecmap::{Keyed, VecMap};

#[derive(Debug, Clone)]
pub struct Profile {
    pub tags: VecMap<Tag>,
}

impl Profile {
    pub fn new() -> Self {
        Self {
            tags: VecMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Tag {
    pub name: String,
    pub count: usize,
    pub attrs: VecMap<Attr>,
    pub children: VecMap<Child>,
    pub text: Values,
}

impl Tag {
    fn new(name: String) -> Self {
        Self {
            name,
            count: 0,
            attrs: VecMap::new(),
            children: VecMap::new(),
            text: Values::new(),
        }
    }

    /// Report whether child tags always appear in groups.
    pub fn grouped(&self) -> bool {
        self.children.iter().all(|c| c.grouped)
    }

    /// Reports whether the tag holds text and nothing else.
    pub fn text_only(&self) -> bool {
        self.attrs.is_empty() && self.children.is_empty() && !self.text.is_whitespace()
    }

    /// Reports whether some instance of the tag holds no text.
    pub fn text_optional(&self) -> bool {
        self.text.count < self.count
    }
}

impl Keyed for Tag {
    type Key = String;

    fn with_key(name: String) -> Self {
        Self::new(name)
    }

    fn key(&self) -> &String {
        &self.name
    }
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub name: String,
    pub values: Values,
}

impl Keyed for Attr {
    type Key = String;

    fn with_key(name: String) -> Self {
        Self::new(name)
    }

    fn key(&self) -> &String {
        &self.name
    }
}

impl Attr {
    fn new(name: String) -> Self {
        Self {
            name,
            values: Values::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Child {
    pub name: String,
    /// Number of times this child was observed.
    pub count: usize,
    /// Minimum observed number of occurrences.
    pub min: usize,
    /// Maximum observed number of occurrences.
    pub max: usize,
    /// Whether this child type always appears in a single group.
    pub grouped: bool,
}

impl Child {
    fn new(name: String) -> Self {
        Self {
            name,
            count: 0,
            min: usize::MAX,
            max: usize::MIN,
            grouped: true,
        }
    }

    pub fn optional(&self) -> bool {
        self.min == 0
    }

    pub fn multiple(&self) -> bool {
        self.max > 1
    }
}

impl Keyed for Child {
    type Key = String;

    fn with_key(name: String) -> Self {
        Self::new(name)
    }

    fn key(&self) -> &String {
        &self.name
    }
}

#[derive(Default, Debug, Clone)]
pub struct Values {
    pub count: usize,
    pub whitespace: usize,
    pub integers: usize,
}

impl Values {
    fn new() -> Self {
        Self::default()
    }

    pub fn is_whitespace(&self) -> bool {
        self.whitespace >= self.count
    }

    pub fn is_integer(&self) -> bool {
        self.integers == self.count && self.integers > 0
    }

    pub fn add(&mut self, s: &str) {
        self.count += 1;

        if s.trim().is_empty() {
            self.whitespace += 1;
        }

        if s.parse::<i32>().is_ok() {
            self.integers += 1;
        }
    }
}
