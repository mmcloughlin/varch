use anyhow::{Context, Result};

use crate::profile::{Child, Profile, Tag, Values};

#[derive(Debug, Clone)]
pub struct Schema {
    pub structs: Vec<Struct>,
}

impl Schema {
    pub fn from_profile(profile: &Profile) -> Result<Schema> {
        let mut structs = Vec::new();
        for tag in profile.tags.iter() {
            if let Type::Struct(_) = Type::from_tag(tag) {
                structs.push(Struct::from_tag(tag, profile)?);
            }
        }
        Ok(Schema { structs })
    }
}

#[derive(Debug, Clone)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<Field>,
}

impl Struct {
    fn from_tag(tag: &Tag, profile: &Profile) -> Result<Struct> {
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
            let child_tag = profile
                .tags
                .get(&child.name)
                .with_context(|| format!("no profile for child tag: {}", child.name))?;
            children.push(Field::from_child(child, Type::from_tag(child_tag)));
        }

        // Text.
        if !tag.text.is_whitespace() {
            if !children.is_empty() {
                mixed = true;
            }
            let quantifier = if tag.text_optional() {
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

        Ok(Struct {
            name: tag.name.clone(),
            fields,
        })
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
    fn from_child(child: &Child, ty: Type) -> Field {
        let quantifier = match (child.optional(), child.multiple()) {
            (true, true) => Quantifier::ZeroOrMore,
            (true, false) => Quantifier::ZeroOrOne,
            (false, true) => Quantifier::OneOrMore,
            (false, false) => Quantifier::One,
        };
        Field::Child {
            name: child.name.clone(),
            ty,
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
            | Field::Text { quantifier } => *quantifier,
            Field::Content { .. } => Quantifier::ZeroOrMore,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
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
    Struct(String),
    Content(String),
}

impl Type {
    fn from_tag(tag: &Tag) -> Type {
        if !tag.text_only() {
            Type::Struct(tag.name.clone())
        } else if tag.text_optional() {
            // The empty text case must be treated as a string.
            Type::String
        } else {
            Type::from_values(&tag.text)
        }
    }

    fn from_values(values: &Values) -> Type {
        if values.is_integer() {
            Type::Integer
        } else {
            Type::String
        }
    }
}
