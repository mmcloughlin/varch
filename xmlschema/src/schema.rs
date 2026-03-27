use crate::profile::{Child, Profile, Tag, Values};

#[derive(Debug, Clone)]
pub struct Schema {
    pub structs: Vec<Struct>,
}

impl Schema {
    pub fn from_profile(profile: &Profile) -> Schema {
        Schema {
            structs: profile.tags.iter().map(Struct::from_tag).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Struct {
    fn from_tag(tag: &Tag) -> Struct {
        let mut fields = Vec::new();

        // Attribute fields.
        for attr in tag.attrs.iter() {
            let ty = Type::from_values(&attr.values);
            let quantifier = if attr.values.count < tag.count {
                Quantifier::ZeroOrOne
            } else {
                Quantifier::One
            };
            fields.push(Field::Attribute {
                name: attr.name.clone(),
                ty,
                quantifier,
            });
        }

        // Child fields.
        let mut mixed = !tag.grouped();
        let mut children = Vec::new();
        for child in tag.children.iter() {
            children.push(Field::from_child(child));
        }

        // Text.
        if !tag.text.is_whitespace() {
            if !children.is_empty() {
                mixed = true;
            }
            let quantifier = if tag.text.count < tag.count {
                Quantifier::ZeroOrOne
            } else {
                Quantifier::One
            };
            children.push(Field::Text { quantifier });
        }

        // Mixed child nodes are wrapped in a value field.
        if mixed {
            fields.push(Field::Content {
                tag_name: tag.name.clone(),
                children,
            });
        } else {
            fields.extend(children);
        }

        Struct {
            name: tag.name.clone(),
            fields,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Field {
    Attribute {
        name: String,
        ty: Type,
        quantifier: Quantifier,
    },
    Child {
        name: String,
        ty: Type,
        quantifier: Quantifier,
    },
    Text {
        quantifier: Quantifier,
    },
    Content {
        tag_name: String,
        children: Vec<Field>,
    },
}

impl Field {
    fn from_child(child: &Child) -> Field {
        let quantifier = match (child.optional(), child.multiple()) {
            (true, true) => Quantifier::ZeroOrMore,
            (true, false) => Quantifier::ZeroOrOne,
            (false, true) => Quantifier::OneOrMore,
            (false, false) => Quantifier::One,
        };
        Field::Child {
            name: child.name.clone(),
            ty: Type::Tag(child.name.clone()),
            quantifier,
        }
    }

    pub fn ty(&self) -> Type {
        match self {
            Field::Attribute { ty, .. } | Field::Child { ty, .. } => ty.clone(),
            Field::Text { .. } => Type::String,
            Field::Content { tag_name, .. } => Type::Content(tag_name.clone()),
        }
    }

    pub fn quantifier(&self) -> Quantifier {
        match self {
            Field::Attribute { quantifier, .. }
            | Field::Child { quantifier, .. }
            | Field::Text { quantifier } => quantifier.clone(),
            Field::Content { .. } => Quantifier::ZeroOrMore,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Quantifier {
    ZeroOrMore,
    OneOrMore,
    ZeroOrOne,
    One,
}

impl Quantifier {
    pub fn multi(&self) -> bool {
        match self {
            Quantifier::ZeroOrMore | Quantifier::OneOrMore => true,
            Quantifier::ZeroOrOne | Quantifier::One => false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Type {
    String,
    Integer,
    Tag(String),
    Content(String),
}

impl Type {
    fn from_values(values: &Values) -> Type {
        if values.is_integer() {
            Type::Integer
        } else {
            Type::String
        }
    }
}
