//! Extract the decode tree from the MRA encodingindex.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use isaspec::{BitPattern, Child, DecodeTree, Discriminator, Edge, Leaf, Node, Region};
use mra::spec::{Decode, Encodings, InstClassSect, Node as HierNode, Spec};

use crate::convert::{column_pattern, discriminator};

/// Build the decode tree over the named encodings.
pub fn build_decode_tree(spec: &Spec, encoding_names: &[&str]) -> Result<DecodeTree> {
    TreeBuilder::new(spec, encoding_names).build()
}

struct TreeBuilder<'a> {
    spec: &'a Spec,
    covered: HashSet<&'a str>,
    sects: HashMap<&'a str, &'a InstClassSect>,
}

impl<'a> TreeBuilder<'a> {
    fn new(spec: &'a Spec, encoding_names: &[&'a str]) -> Self {
        // Index every iclass section by name so the hierarchy walk can
        // resolve an InstClass reference. A reference with no section is
        // a dangling pointer that bails during lowering, distinct from
        // an iclass that is merely out of scope.
        let sects = spec
            .inst_class_sects
            .iter()
            .map(|sect| (sect.inst_table.iclass.as_str(), sect))
            .collect();
        Self {
            spec,
            covered: encoding_names.iter().copied().collect(),
            sects,
        }
    }

    fn build(self) -> Result<DecodeTree> {
        // The encodingindex hierarchy discriminates down to an iclass;
        // each iclass instruction table discriminates the rest of the way
        // to an encoding. Lowering prunes every subtree reaching no
        // covered encoding and extends each surviving iclass with a
        // within-iclass node over its covered encodings. The top group is
        // anonymous, so it becomes the unnamed root node.
        match self.lower_node(&self.spec.encodings)? {
            LoweredNode::Reached(root) => Ok(DecodeTree { root }),
            LoweredNode::Unallocated | LoweredNode::Unsupported => {
                bail!("decode tree is empty: no covered encoding reached a leaf")
            }
        }
    }

    /// Lower a hierarchy subtree to the node that discriminates it.
    fn lower_node(&self, encodings: &Encodings) -> Result<LoweredNode> {
        match encodings {
            Encodings::Unallocated { .. } => Ok(LoweredNode::Unallocated),
            Encodings::InstClass { name } => {
                let sect =
                    self.sects.get(name.as_str()).copied().with_context(|| {
                        format!("encodingindex references unknown iclass `{name}`")
                    })?;
                self.lower_iclass(sect)
            }
            Encodings::Group { nodes, .. } => self.lower_group(nodes),
        }
    }

    /// Lower a group into a node routing to its surviving child regions.
    fn lower_group(&self, nodes: &[HierNode]) -> Result<LoweredNode> {
        let mut fields: Option<Vec<Discriminator>> = None;
        let mut edges = Vec::new();
        for node in nodes {
            // A group's children are named regions (groups or iclasses);
            // descend into each that reaches a covered encoding. An
            // unallocated or unsupported region carries no covered
            // encoding, so it contributes no edge and the tree stays
            // scoped to the covered encodings.
            let region = match self.lower_node(&node.encodings)? {
                LoweredNode::Reached(node) => node,
                LoweredNode::Unallocated | LoweredNode::Unsupported => continue,
            };
            let name = region_name(&node.encodings)?;
            let guards = lower_decode(&node.decode)?;
            let node_fields: Vec<Discriminator> = guards.iter().map(|g| g.field.clone()).collect();
            let patterns = guards.into_iter().map(|g| g.pattern).collect();
            match &fields {
                None => fields = Some(node_fields),
                Some(shared) if *shared == node_fields => {}
                Some(shared) => bail!(
                    "group children test different decode fields: {shared:?} vs {node_fields:?}"
                ),
            }
            edges.push(Edge {
                patterns,
                child: Child::Region(Region { name, node: region }),
            });
        }
        match fields {
            Some(fields) => Ok(LoweredNode::Reached(Node { fields, edges })),
            None => Ok(LoweredNode::Unsupported),
        }
    }

    /// Lower an iclass into a node routing to its covered encodings.
    fn lower_iclass(&self, sect: &InstClassSect) -> Result<LoweredNode> {
        // The instruction table names the discriminating fields; their
        // positions come from the iclass register diagram.
        let fields = sect
            .inst_table
            .decode_fields
            .iter()
            .map(|name| {
                let setting = sect
                    .reg_diagram
                    .field_settings
                    .field(name)
                    .with_context(|| {
                        format!(
                            "decode field `{name}` not in iclass `{}` regdiagram",
                            sect.inst_table.iclass,
                        )
                    })?;
                discriminator(&setting.field)
            })
            .collect::<Result<Vec<_>>>()?;

        let mut edges = Vec::new();
        for case in &sect.inst_table.cases {
            if !self.covered.contains(case.encname.as_str()) {
                continue;
            }
            if case.patterns.len() != fields.len() {
                bail!(
                    "encoding `{}` has {} patterns for {} decode fields",
                    case.encname,
                    case.patterns.len(),
                    fields.len(),
                );
            }
            let patterns = case
                .patterns
                .iter()
                .zip(&fields)
                .map(|(pattern, range)| column_pattern(pattern, range.width))
                .collect::<Result<Vec<_>>>()?;
            edges.push(Edge {
                patterns,
                child: Child::Leaf(Leaf {
                    entry: case.encname.clone(),
                }),
            });
        }

        if edges.is_empty() {
            return Ok(LoweredNode::Unsupported);
        }
        Ok(LoweredNode::Reached(Node { fields, edges }))
    }
}

/// Outcome of lowering a hierarchy subtree to a node.
enum LoweredNode {
    /// Reaches at least one covered encoding.
    Reached(Node),
    /// Architecturally unallocated (UNDEF).
    Unallocated,
    /// An unsupported encoding.
    Unsupported,
}

/// The name of a child region: its group or iclass name.
fn region_name(encodings: &Encodings) -> Result<String> {
    match encodings {
        Encodings::Group {
            name: Some(name), ..
        } => Ok(name.clone()),
        Encodings::InstClass { name } => Ok(name.clone()),
        Encodings::Group { name: None, .. } | Encodings::Unallocated { .. } => {
            bail!(
                "expected a named region (group or iclass), found an anonymous or unallocated node"
            )
        }
    }
}

/// A column a hierarchy node tests and the pattern its edge requires.
struct Guard {
    field: Discriminator,
    pattern: BitPattern,
}

/// Lower a hierarchy node's decode constraint to its per-column guards.
fn lower_decode(decode: &Decode) -> Result<Vec<Guard>> {
    decode
        .matches
        .iter()
        .map(|m| {
            let field = discriminator(&m.field)?;
            let pattern = column_pattern(&m.pattern, field.width)?;
            Ok(Guard { field, pattern })
        })
        .collect()
}
