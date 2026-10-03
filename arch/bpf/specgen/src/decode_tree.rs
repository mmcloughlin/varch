//! The decode tree derived from the entries.
//!
//! RFC 9669 Section 3.1 divides the opcode into `specific` and `class`, and
//! says of the first, "The format of these bits varies by instruction class".
//! This module builds a decode tree that routes on the fields of the
//! instruction, taken one by one starting with class. At each level of the
//! tree, a field is chosen for splitting when every entry fixes it, and not all
//! values are the same.

use anyhow::{Result, bail};
use indexmap::IndexMap;
use isaspec::{
    BitPattern, Child, DecodeTree, Discriminator, Edge, Entry, Leaf, Node, Region, Segment,
};

use crate::layout::Field;
use crate::naming::Tables;

/// The fields a level of the tree may route on, in order.
///
/// This list includes different divisions of the opcode into parts. For
/// example, arithmetic instructions and memory instructions differ on their
/// opcode layout. Since the tree splits on class at its root, each path
/// through the tree encounters only one division of the opcode.
const LEVELS: [Field; 9] = [
    Field::CLASS,
    Field::SOURCE,
    Field::CODE,
    Field::MODE,
    Field::SIZE,
    Field::OFFSET,
    Field::SRC_REG,
    Field::IMM,
    Field::DST_REG,
];

/// Derive the tree routing a word to its entry.
pub fn build_decode_tree(entries: &[Entry], tables: &Tables) -> Result<DecodeTree> {
    let group: Vec<&Entry> = entries.iter().collect();
    let mut builder = TreeBuilder {
        tables,
        path: Vec::new(),
    };
    Ok(DecodeTree {
        root: builder.build_node(&group, &LEVELS)?,
    })
}

/// Recursive builder of the decode tree.
struct TreeBuilder<'a> {
    /// The tables the levels are named from.
    tables: &'a Tables,
    /// The names of the levels above the node being built.
    path: Vec<String>,
}

impl TreeBuilder<'_> {
    /// Build the node routing the given group.
    ///
    /// The node routes on the first of the fields that separates the group,
    /// leaving the rest to the nodes under it.
    fn build_node(&mut self, group: &[&Entry], fields: &[Field]) -> Result<Node> {
        let [field, rest @ ..] = fields else {
            let names: Vec<&str> = group.iter().map(|entry| entry.name.as_str()).collect();
            bail!("no field separates {names:?}");
        };

        // Attempt to split the group by the current field. If this field does
        // not distinguish the entries, move on to the rest of the fields.
        let Some(members_by_value) = split_by_field(group, field) else {
            return self.build_node(group, rest);
        };

        // Build an edge for each value of the field, routing to its child.
        let mut edges = Vec::new();
        for (value, members) in members_by_value {
            self.path.push(self.level_name(field, value)?);
            let child = self.build_child(&members, rest)?;
            self.path.pop();
            edges.push(Edge {
                patterns: vec![BitPattern::fixed(value, field.width)?],
                child,
            });
        }
        Ok(Node {
            fields: vec![field_discriminator(field)],
            edges,
        })
    }

    /// The child an edge reaches.
    ///
    /// A leaf when one entry remains. Otherwise, a region routing on the rest
    /// of the fields.
    fn build_child(&mut self, members: &[&Entry], fields: &[Field]) -> Result<Child> {
        if let [only] = members {
            return Ok(Child::Leaf(Leaf {
                entry: only.name.clone(),
            }));
        }
        Ok(Child::Region(Region {
            name: self.path.join("_"),
            node: self.build_node(members, fields)?,
        }))
    }

    /// The name of the level under a value of the field: the RFC's, where it
    /// names the value, else the field and the value.
    fn level_name(&self, field: &Field, value: u64) -> Result<String> {
        if let Some(name) = self.tables.field_value_name(field, value)? {
            return Ok(name.to_string());
        }
        Ok(format!("{}_{value}", field.name))
    }
}

/// Split the group by the field's value.
///
/// Returns the partitioned entries only when every entry of the group fixes
/// the field, and not all values are the same.
fn split_by_field<'a>(group: &[&'a Entry], field: &Field) -> Option<IndexMap<u64, Vec<&'a Entry>>> {
    let mut members_by_value = IndexMap::new();
    for entry in group {
        let Some(Segment::Fixed(slice)) = entry.encoding.segment(field.name) else {
            return None;
        };
        members_by_value
            .entry(slice.value.as_pattern().value())
            .or_insert_with(Vec::new)
            .push(*entry);
    }
    if members_by_value.len() < 2 {
        return None;
    }
    Some(members_by_value)
}

/// The discriminator routing on a field.
fn field_discriminator(field: &Field) -> Discriminator {
    Discriminator {
        name: field.name.to_string(),
        lsb: field.lsb,
        width: field.width,
    }
}
