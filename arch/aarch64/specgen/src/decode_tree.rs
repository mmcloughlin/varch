//! Extract the decode tree from the MRA encodingindex.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use isaspec::{
    BitPattern, Child, Compare, Comparison, DecodeTree, Discriminator, Edge, Encoding, Entry, Leaf,
    Node, Predicate, Region, SegmentType,
};
use mra::spec::{ClassSect, Decode, Encodings, Mask, Match, Pattern, Spec};

use crate::convert::{bit_pattern, column_pattern, discriminator};

/// Build the decode tree over the given entries.
pub fn build_decode_tree(spec: &Spec, entries: &[Entry]) -> Result<DecodeTree> {
    TreeBuilder::new(spec, entries).build()
}

struct TreeBuilder<'a> {
    spec: &'a Spec,
    /// The layout of each covered encoding, by name.
    covered: HashMap<&'a str, &'a Encoding>,
    sects: HashMap<&'a str, &'a ClassSect>,
}

impl<'a> TreeBuilder<'a> {
    fn new(spec: &'a Spec, entries: &'a [Entry]) -> Self {
        // Index every iclass section by name so the hierarchy walk can
        // resolve a class reference. A reference with no section is
        // a dangling pointer that bails during lowering, distinct from
        // an iclass that is merely out of scope.
        let sects = spec
            .class_sects
            .iter()
            .map(|sect| (sect.inst_table.iclass.as_str(), sect))
            .collect();
        Self {
            spec,
            covered: entries
                .iter()
                .map(|entry| (entry.name.as_str(), &entry.encoding))
                .collect(),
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
            Encodings::Class { name } => {
                let sect =
                    self.sects.get(name.as_str()).copied().with_context(|| {
                        format!("encodingindex references unknown class `{name}`")
                    })?;
                self.lower_class(sect)
            }
            Encodings::Group { nodes, .. } => self.lower_group(nodes),
        }
    }

    /// Lower a group into a node routing to its surviving child regions.
    fn lower_group(&self, nodes: &[mra::spec::Node]) -> Result<LoweredNode> {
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
            let name = node
                .encodings
                .name()
                .context("covered child region has no name")?;

            // Skip an unconditional node.
            let child = match region.unconditional_child() {
                Some(child) => child.clone(),
                None => Child::Region(Region {
                    name: name.to_string(),
                    node: region,
                }),
            };

            // Route to the child on its guards.
            let guards = self.lower_decode(name, &node.decode, &child)?;
            let node_fields: Vec<Discriminator> = guards.iter().map(|g| g.field.clone()).collect();
            let patterns = guards.into_iter().map(|g| g.pattern).collect();
            match &fields {
                None => fields = Some(node_fields),
                Some(shared) if *shared == node_fields => {}
                Some(shared) => bail!(
                    "group children test different decode fields: {shared:?} vs {node_fields:?}"
                ),
            }
            edges.push(Edge { patterns, child });
        }
        match fields {
            Some(fields) => Ok(LoweredNode::Reached(Node { fields, edges })),
            None => Ok(LoweredNode::Unsupported),
        }
    }

    /// Lower a class into a node routing to its covered encodings.
    fn lower_class(&self, sect: &ClassSect) -> Result<LoweredNode> {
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
                            "decode field `{name}` not in class `{}` regdiagram",
                            sect.inst_table.iclass,
                        )
                    })?;
                discriminator(&setting.field)
            })
            .collect::<Result<Vec<_>>>()?;

        let mut edges = Vec::new();
        for case in &sect.inst_table.cases {
            if !self.covered.contains_key(case.encname.as_str()) {
                continue;
            }
            let leaf = Leaf {
                entry: case.encname.clone(),
            };
            if case.patterns.len() != fields.len() {
                bail!(
                    "encoding `{}` has {} patterns for {} decode fields",
                    case.encname,
                    case.patterns.len(),
                    fields.len(),
                );
            }
            let mut patterns = Vec::new();
            for (pattern, column) in case.patterns.iter().zip(&fields) {
                patterns.push(match pattern {
                    Pattern::Mask(_) | Pattern::Any => column_pattern(pattern, column.width)?,
                    Pattern::Not(excluded) => self
                        .excluded_column(column, excluded, &[&leaf])
                        .with_context(|| format!("iclass `{}`", sect.inst_table.iclass))?,
                });
            }
            edges.push(Edge {
                patterns,
                child: Child::Leaf(leaf),
            });
        }

        if edges.is_empty() {
            return Ok(LoweredNode::Unsupported);
        }
        Ok(LoweredNode::Reached(Node { fields, edges }))
    }

    /// Lower a hierarchy node's decode constraint to its per-column guards.
    ///
    /// `child` is what the node's edge reaches, the region named `region`.
    fn lower_decode(&self, region: &str, decode: &Decode, child: &Child) -> Result<Vec<Guard>> {
        decode
            .matches
            .iter()
            .map(|m| self.lower_match(region, m, child))
            .collect()
    }

    /// Lower one column of a hierarchy node's decode constraint to its guard.
    fn lower_match(&self, region: &str, m: &Match, child: &Child) -> Result<Guard> {
        let field = discriminator(&m.field)?;
        let pattern = match &m.pattern {
            Pattern::Mask(_) | Pattern::Any => column_pattern(&m.pattern, field.width)?,
            Pattern::Not(excluded) => self
                .excluded_column(&field, excluded, &child.leaves())
                .with_context(|| format!("decode region `{region}`"))?,
        };
        Ok(Guard { field, pattern })
    }

    /// The pattern an edge takes for a column that excludes `excluded`.
    ///
    /// This only supports exclusions every encoding below the edge already
    /// rules out, by its fixed bits or by the type of the field the column
    /// tests. Once confirmed, the column is considered unconstrained.
    /// Otherwise the exclusion is unsupported, and lowering fails.
    fn excluded_column(
        &self,
        column: &Discriminator,
        excluded: &Mask,
        leaves: &[&Leaf],
    ) -> Result<BitPattern> {
        let footprint = column.footprint(&bit_pattern(excluded)?)?;
        for leaf in leaves {
            // Find the encoding the leaf names.
            let encoding = self.covered.get(leaf.entry.as_str()).with_context(|| {
                format!(
                    "decode tree leaf `{}` names no covered encoding",
                    leaf.entry
                )
            })?;

            // Check its fixed bits or its field's type rule the value out.
            if !encoding.fixed()?.conflicts_with(&footprint)
                && !type_excludes(encoding, column, excluded)
            {
                bail!(
                    "`{}` needs the unsupported exclusion `{} != {excluded}`",
                    leaf.entry,
                    column.name,
                );
            }
        }
        BitPattern::any(column.width)
    }
}

/// Reports whether the type of the field a column tests excludes the whole
/// value `excluded`.
fn type_excludes(encoding: &Encoding, column: &Discriminator, excluded: &Mask) -> bool {
    let Some(field) = encoding.field(&column.name) else {
        return false;
    };
    let Some(SegmentType::Refined(refined)) = &field.declared_ty else {
        return false;
    };
    let Predicate::Compare(Compare {
        comparison: Comparison::NotEqual,
        value,
    }) = &refined.predicate;
    excluded.concrete() && *value == u64::from(excluded.value())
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

/// A column a hierarchy node tests and the pattern its edge requires.
struct Guard {
    field: Discriminator,
    pattern: BitPattern,
}
