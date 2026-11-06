use std::{
    fmt::{self, Write},
    iter::zip,
    str::FromStr,
};

use anyhow::{Context, Result, bail};

use crate::encodedin::EncodedIn;
use crate::{schema, xml};

#[derive(Debug, Clone)]
pub struct Spec {
    pub encodings: Encodings,
    pub class_sects: Vec<ClassSect>,
    pub inst_form_sects: Vec<InstFormSect>,
}

impl Spec {
    pub fn from_xml(x: &xml::Spec) -> Result<Self> {
        let encoding_index = x.encoding_index()?;
        let iform_instruction_sections = x.iform_instruction_sections()?;
        Ok(Self {
            encodings: (&encoding_index).try_into()?,
            class_sects: encoding_index
                .iclass_sect()
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
            inst_form_sects: iform_instruction_sections
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Node {
    pub header: String,
    pub decode: Decode,
    pub encodings: Encodings,
}

impl TryFrom<&schema::Node> for Node {
    type Error = anyhow::Error;

    fn try_from(node: &schema::Node) -> Result<Self> {
        Ok(Self {
            header: node.header.clone(),
            decode: (&node.decode).try_into()?,
            encodings: node.try_into()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Decode {
    pub matches: Vec<Match>,
}

impl Decode {
    pub fn is_unconditional(&self) -> bool {
        self.matches.iter().all(|m| m.pattern == Pattern::Any)
    }
}

impl TryFrom<&schema::Decode> for Decode {
    type Error = anyhow::Error;

    fn try_from(decode: &schema::Decode) -> Result<Self> {
        Ok(Self {
            matches: decode
                .bit_field
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Match {
    pub field: Field,
    pub pattern: Pattern,
}

impl TryFrom<&schema::BitField> for Match {
    type Error = anyhow::Error;

    fn try_from(bit_field: &schema::BitField) -> Result<Self> {
        if bit_field.c.len() != 1 {
            bail!("expected decode field to have one value");
        }
        Ok(Self {
            field: bit_field.try_into()?,
            pattern: (&bit_field.c[0]).try_into()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pattern {
    Mask(Mask),
    Not(Mask),
    Any,
}

impl Pattern {
    pub fn concrete(&self) -> bool {
        match self {
            Pattern::Mask(mask) => mask.concrete(),
            Pattern::Not(_) | Pattern::Any => false,
        }
    }
}

impl FromStr for Pattern {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(if s.is_empty() {
            Self::Any
        } else if let Some(mask) = s.strip_prefix("!= ") {
            Self::Not(mask.parse()?)
        } else {
            Self::Mask(s.parse()?)
        })
    }
}

impl TryFrom<&schema::C> for Pattern {
    type Error = anyhow::Error;

    fn try_from(c: &schema::C) -> Result<Self> {
        match &c.char_data {
            Some(c) => c.parse(),
            None => Ok(Self::Any),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub bits: Vec<Bit>,
}

impl Mask {
    /// Mask of `width` unconstrained bits.
    pub fn any(width: usize) -> Self {
        Self {
            bits: vec![Bit::Any; width],
        }
    }

    pub fn concrete(&self) -> bool {
        self.bits.iter().all(Bit::concrete)
    }

    /// The bits pinned to a concrete value, as a bit set.
    pub fn mask(&self) -> u32 {
        self.bits
            .iter()
            .fold(0, |mask, bit| (mask << 1) | u32::from(bit.concrete()))
    }

    /// The value of the pinned bits, with the rest zero.
    pub fn value(&self) -> u32 {
        self.bits.iter().fold(0, |value, bit| {
            (value << 1) | u32::from(bit.value().unwrap_or(false))
        })
    }

    /// Reports whether `value` has the mask's pinned bits.
    pub fn matches(&self, value: u32) -> bool {
        value & self.mask() == self.value()
    }
}

impl FromStr for Mask {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(Self {
            bits: s.chars().map(TryInto::try_into).collect::<Result<_>>()?,
        })
    }
}

impl fmt::Display for Mask {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for bit in &self.bits {
            write!(f, "{bit}")?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Bit {
    Zero,
    One,
    Any,
}

impl Bit {
    pub fn concrete(&self) -> bool {
        self.value().is_some()
    }

    /// The value of a concrete bit.
    pub fn value(&self) -> Option<bool> {
        match self {
            Bit::Zero => Some(false),
            Bit::One => Some(true),
            Bit::Any => None,
        }
    }

    pub fn to_char(&self) -> char {
        match self {
            Bit::Zero => '0',
            Bit::One => '1',
            Bit::Any => 'x',
        }
    }
}

impl fmt::Display for Bit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_char(self.to_char())
    }
}

impl TryFrom<char> for Bit {
    type Error = anyhow::Error;

    fn try_from(c: char) -> Result<Bit> {
        Ok(match c {
            '0' => Bit::Zero,
            '1' => Bit::One,
            'x' => Bit::Any,
            _ => bail!("invalid bit pattern: '{c}'"),
        })
    }
}

#[derive(Debug, Clone)]
pub enum Encodings {
    Group {
        name: Option<String>,
        reg_diagram: RegDiagram,
        nodes: Vec<Node>,
    },
    Class {
        name: String,
    },
    Unallocated {
        name: String,
    },
}

impl Encodings {
    /// The node's name. Only the anonymous root group lacks one.
    pub fn name(&self) -> Option<&str> {
        match self {
            Encodings::Group { name, .. } => name.as_deref(),
            Encodings::Class { name } | Encodings::Unallocated { name } => Some(name),
        }
    }
}

impl TryFrom<&schema::Encodingindex> for Encodings {
    type Error = anyhow::Error;

    fn try_from(idx: &schema::Encodingindex) -> Result<Self, Self::Error> {
        let hierarchy = idx
            .hierarchy()
            .context("encoding index should have hierarchy")?;
        Ok(Encodings::Group {
            name: None,
            reg_diagram: (&hierarchy.regdiagram).try_into()?,
            nodes: hierarchy
                .node
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

impl TryFrom<&schema::Node> for Encodings {
    type Error = anyhow::Error;

    fn try_from(node: &schema::Node) -> Result<Encodings> {
        Ok(
            match (
                &node.groupname,
                &node.iclass,
                node.unallocated,
                &node.regdiagram,
            ) {
                // Group: should have a group name attribute, and further encoding fields.
                (Some(groupname), None, None, Some(regdiagram)) => {
                    if node.node.is_empty() {
                        bail!("group node should have child nodes");
                    }
                    Encodings::Group {
                        name: Some(groupname.clone()),
                        reg_diagram: regdiagram.try_into()?,
                        nodes: node
                            .node
                            .iter()
                            .map(TryInto::try_into)
                            .collect::<Result<_>>()?,
                    }
                }

                // Class: should only have an iclass name attribute.
                (None, Some(iclass), None, None) => {
                    if !node.node.is_empty() {
                        bail!("iclass node should not have child nodes");
                    }
                    Encodings::Class {
                        name: iclass.clone(),
                    }
                }

                // Unallocated: should also have an iclass name attribute.
                (None, Some(iclass), Some(unallocated), None) => {
                    if unallocated != 1 {
                        bail!("unexpected unallocated attribute value");
                    }
                    if !node.node.is_empty() {
                        bail!("iclass node should not have child nodes");
                    }
                    Encodings::Unallocated {
                        name: iclass.clone(),
                    }
                }

                _ => bail!("unexpected node parameters"),
            },
        )
    }
}

#[derive(Debug, Clone)]
pub struct ClassSect {
    pub id: String,
    pub title: String,
    pub reg_diagram: RegDiagram,
    pub inst_table: InstTable,
}

impl TryFrom<&schema::IclassSect> for ClassSect {
    type Error = anyhow::Error;

    fn try_from(iclass_sect: &schema::IclassSect) -> Result<Self> {
        Ok(Self {
            id: iclass_sect.id.clone(),
            title: iclass_sect.title.clone(),
            reg_diagram: (&iclass_sect.regdiagram).try_into()?,
            inst_table: (&iclass_sect.instructiontable).try_into()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct InstTable {
    pub iclass: String,
    pub decode_fields: Vec<String>,
    pub cases: Vec<InstTableCase>,
}

impl TryFrom<&schema::Instructiontable> for InstTable {
    type Error = anyhow::Error;

    fn try_from(table: &schema::Instructiontable) -> Result<Self> {
        // Extract field names from the table header.
        //
        // Field names appear in a second header row, for example:
        //
        //  <thead class="instructiontable">
        //    <tr id="heading1">
        //      ...
        //    </tr>
        //    <tr id="heading2">
        //      <th class="bitfields">CRm</th>
        //      <th class="bitfields">op2</th>
        //      <th class="bitfields">Rt</th>
        //    </tr>
        //  </thead>
        let mut decode_fields = Vec::new();
        for tr in &table.thead.tr {
            if tr.id.as_deref() == Some("heading2") {
                for th in &tr.th {
                    if th.class.as_deref() == Some("bitfields") {
                        decode_fields.push(th.char_data.clone());
                    }
                }
            }
        }

        // Table body lists decoding cases.
        let mut cases = Vec::new();
        for tr in &table.tbody.tr {
            let mut tds = tr.td.iter();

            // First cells correspond to the decode fields, in order;
            // each carries that field's pattern for this case.
            let mut patterns = Vec::new();
            for _ in &decode_fields {
                let td = tds.next().context("expected field pattern")?;
                if td.class.as_deref() != Some("bitfield") {
                    bail!("expected bitfield cell");
                }
                let pattern = match td.char_data() {
                    Some(s) => s.parse()?,
                    None => Pattern::Any,
                };
                patterns.push(pattern);
            }

            // Next cell should be the instruction form, unless this class is undefined.
            let td = tds.next().context("expected instruction form cell")?;
            if td.class.as_deref() != Some("iformname") {
                bail!("expected instruction form cell");
            }

            let form = match (tr.undef, &td.iformid) {
                (Some(undef), None) => {
                    if undef != 1 {
                        bail!("unexpected undef attribute value");
                    }
                    Form::Unallocated
                }
                (None, Some(id)) => {
                    let encname = tr.encname.clone().context("expected encname")?;
                    Form::Form {
                        id: id.clone(),
                        encname,
                    }
                }
                _ => bail!("instruction class should be undefined or have a form id"),
            };

            // Add decoding case.
            let encname = tr.encname.clone().context("expected encname")?;
            let case = InstTableCase {
                encname,
                patterns,
                form,
            };
            cases.push(case);
        }

        Ok(Self {
            iclass: table.iclass.clone(),
            decode_fields,
            cases,
        })
    }
}

#[derive(Debug, Clone)]
pub struct InstTableCase {
    pub encname: String,
    /// One pattern per [`InstTable::decode_fields`], in order.
    pub patterns: Vec<Pattern>,
    pub form: Form,
}

#[derive(Debug, Clone)]
pub enum Form {
    Form { id: String, encname: String },
    Unallocated,
}

#[derive(Debug, Clone)]
pub struct InstFormSect {
    pub id: String,
    pub title: String,
    pub heading: String,
    pub form: InstForm,
    pub explanations: Vec<Explanation>,
}

impl InstFormSect {
    pub fn explanations_for(&self, encoding_name: &str) -> Vec<&Explanation> {
        self.explanations
            .iter()
            .filter(|e| e.encoding_names.iter().any(|n| n == encoding_name))
            .collect()
    }
}

impl TryFrom<&schema::Instructionsection> for InstFormSect {
    type Error = anyhow::Error;

    fn try_from(inst_sect: &schema::Instructionsection) -> Result<Self> {
        let explanations = match inst_sect.explanations.as_ref() {
            Some(e) if e.scope != "all" => {
                bail!("unexpected explanations scope: {:?}", e.scope)
            }
            Some(e) => e
                .explanation
                .iter()
                .map(|x| {
                    Explanation::try_from(x)
                        .with_context(|| format!("explanation `{}`", x.symbol.link))
                })
                .collect::<Result<_>>()?,
            None => Vec::new(),
        };
        Ok(Self {
            id: inst_sect.id.clone(),
            title: inst_sect.title.clone(),
            heading: inst_sect.heading.clone(),
            form: inst_sect.try_into()?,
            explanations,
        })
    }
}

/// What a page describes: an instruction, or an alias of one. Lifted from
/// the XML `type` attribute.
#[derive(Debug, Clone)]
pub enum InstForm {
    Instruction(Instruction),
    Alias(Alias),
}

impl InstForm {
    /// The instruction the page describes, where it describes one.
    pub fn as_instruction(&self) -> Option<&Instruction> {
        match self {
            Self::Instruction(instruction) => Some(instruction),
            Self::Alias(_) => None,
        }
    }

    /// Every class on the page, whichever kind of page it is.
    pub fn classes(&self) -> Vec<&Class> {
        match self {
            Self::Instruction(instruction) => {
                instruction.classes.iter().map(|c| &c.class).collect()
            }
            Self::Alias(alias) => alias.classes.iter().collect(),
        }
    }
}

impl TryFrom<&schema::Instructionsection> for InstForm {
    type Error = anyhow::Error;

    fn try_from(inst_sect: &schema::Instructionsection) -> Result<Self> {
        Ok(match inst_sect.ty.as_str() {
            "instruction" => Self::Instruction(inst_sect.try_into()?),
            "alias" => Self::Alias(inst_sect.try_into()?),
            other => bail!("unexpected instruction section type: {other:?}"),
        })
    }
}

/// A page describing an instruction.
#[derive(Debug, Clone)]
pub struct Instruction {
    /// The execute block, shared by every class on the page.
    pub operation: Pseudocode,
    /// The decode block shared across the page's classes, where there is one.
    pub shared_decode: Option<Pseudocode>,
    pub classes: Vec<InstructionClass>,
}

impl TryFrom<&schema::Instructionsection> for Instruction {
    type Error = anyhow::Error;

    fn try_from(inst_sect: &schema::Instructionsection) -> Result<Self> {
        let mut operation = None;
        let mut shared_decode = None;
        for ps in inst_sect.ps_section.iter().flat_map(|s| &s.ps) {
            let code = (&ps.pstext).try_into()?;
            let replaced = match ps.secttype.as_str() {
                "Operation" => operation.replace(code),
                "Shared Decode" => shared_decode.replace(code),
                other => bail!("unexpected pseudocode section type: {other:?}"),
            };
            if replaced.is_some() {
                bail!("more than one {:?} section on the page", ps.secttype);
            }
        }
        let classes = inst_sect
            .classes
            .as_ref()
            .context("instruction page should have classes")?;
        Ok(Self {
            operation: operation.context("instruction page has no operation section")?,
            shared_decode,
            classes: classes
                .iclass
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

/// A page describing an alias: an alternative assembly syntax for
/// encodings a base instruction page already covers.
#[derive(Debug, Clone)]
pub struct Alias {
    pub classes: Vec<Class>,
}

impl TryFrom<&schema::Instructionsection> for Alias {
    type Error = anyhow::Error;

    fn try_from(inst_sect: &schema::Instructionsection) -> Result<Self> {
        let classes = inst_sect
            .classes
            .as_ref()
            .context("alias page should have classes")?;
        // An alias takes its meaning from the encodings it renames, so it
        // declares no pseudocode of its own. Bail rather than drop any that
        // turns up.
        if !inst_sect.ps_section.is_empty() || classes.iclass.iter().any(|c| c.ps_section.is_some())
        {
            bail!("alias page `{}` carries pseudocode", inst_sect.id);
        }
        Ok(Self {
            classes: classes
                .iclass
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

/// A class on an instruction page.
///
/// These additionally carry decode pseudocode.
#[derive(Debug, Clone)]
pub struct InstructionClass {
    pub class: Class,
    pub decode: Pseudocode,
}

impl TryFrom<&schema::Iclass> for InstructionClass {
    type Error = anyhow::Error;

    fn try_from(iclass: &schema::Iclass) -> Result<Self> {
        let ps_section = iclass
            .ps_section
            .as_ref()
            .with_context(|| format!("class `{}` has no decode section", iclass.id))?;
        let [ps] = ps_section.ps.as_slice() else {
            bail!(
                "class `{}` has {} decode sections",
                iclass.id,
                ps_section.ps.len()
            );
        };
        if ps.secttype != "noheading" {
            bail!("unexpected class section type: {:?}", ps.secttype);
        }
        Ok(Self {
            class: iclass.try_into()?,
            decode: (&ps.pstext).try_into()?,
        })
    }
}

/// One of the named divisions a page splits into, such as `Post-index` or
/// `64-bit`.
#[derive(Debug, Clone)]
pub struct Class {
    pub name: String,
    pub id: String,
    pub doc_vars: DocVars,
    pub arch_variant: Option<ArchVariant>,
    pub reg_diagram: RegDiagram,
    pub encodings: Vec<Encoding>,
}

impl Class {
    /// Top-level categorization for the class.
    pub fn category(&self) -> Option<&str> {
        // Derive a category from the regdiagram psname.
        //
        // Example: "A64.ldst.ldst_pac.LDRAA_64_ldst_pac"
        let n = self.reg_diagram.psname.as_deref()?.strip_prefix("A64.")?;
        n.split('.').next()
    }

    /// The architecture's own classification of the class, such as `general`
    /// or `system`.
    pub fn instruction_class(&self) -> Option<&str> {
        self.doc_vars.get("instr-class")
    }
}

impl TryFrom<&schema::Iclass> for Class {
    type Error = anyhow::Error;

    fn try_from(iclass: &schema::Iclass) -> Result<Self> {
        Ok(Self {
            name: iclass.name.clone(),
            id: iclass.id.clone(),
            doc_vars: (&iclass.docvars).into(),
            arch_variant: iclass
                .arch_variants
                .as_ref()
                .map(TryInto::try_into)
                .transpose()?,
            reg_diagram: (&iclass.regdiagram).try_into()?,
            encodings: iclass
                .encoding
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Encoding {
    pub name: String,
    pub label: String,
    pub field_settings: FieldSettings,
    pub asmtemplate: Asmtemplate,
    pub arch_variant: Option<ArchVariant>,
}

impl TryFrom<&schema::Encoding> for Encoding {
    type Error = anyhow::Error;

    fn try_from(encoding: &schema::Encoding) -> Result<Self> {
        Ok(Self {
            name: encoding.name.clone(),
            label: encoding.label.clone(),
            field_settings: encoding.bit_field.as_slice().try_into()?,
            asmtemplate: (&encoding.asmtemplate).try_into()?,
            arch_variant: encoding
                .arch_variants
                .as_ref()
                .map(TryInto::try_into)
                .transpose()?,
        })
    }
}

/// A variant of the Arm architecture a class or encoding is defined for.
/// Lifted from the XML `<arch_variant>` element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchVariant {
    /// The feature the variant requires: one such as `FEAT_LSE`, or a
    /// condition such as `FEAT_SVE || FEAT_SME`.
    pub feature: String,
    /// Text describing the variant: a version such as `v8Ap1`, or a
    /// condition such as `v8Ap2 && PROFILE_A`.
    pub name: String,
}

impl TryFrom<&schema::ArchVariants> for ArchVariant {
    type Error = anyhow::Error;

    fn try_from(arch_variants: &schema::ArchVariants) -> Result<Self> {
        let arch_variant = &arch_variants.arch_variant;
        Ok(Self {
            feature: arch_variant.feature.clone(),
            name: arch_variant.name.clone().with_context(|| {
                format!("arch variant `{}` has no `name`", arch_variant.feature)
            })?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct Asmtemplate {
    pub items: Vec<AsmtemplateItem>,
}

/// Render the template as it appears in the MRA.
impl fmt::Display for Asmtemplate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for item in &self.items {
            match item {
                AsmtemplateItem::Text(text) => f.write_str(text)?,
                AsmtemplateItem::Placeholder(placeholder) => write!(f, "{}", placeholder.notation)?,
            }
        }
        Ok(())
    }
}

impl TryFrom<&schema::Asmtemplate> for Asmtemplate {
    type Error = anyhow::Error;

    fn try_from(asmtemplate: &schema::Asmtemplate) -> Result<Self> {
        Ok(Self {
            items: asmtemplate
                .content
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone)]
pub enum AsmtemplateItem {
    Text(String),
    Placeholder(Placeholder),
}

impl TryFrom<&schema::AsmtemplateContent> for AsmtemplateItem {
    type Error = anyhow::Error;

    fn try_from(content: &schema::AsmtemplateContent) -> Result<Self> {
        match content {
            schema::AsmtemplateContent::Text(text) => Ok(AsmtemplateItem::Text(text.to_string())),
            schema::AsmtemplateContent::A(a) => {
                Ok(AsmtemplateItem::Placeholder(a.as_ref().try_into()?))
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placeholder {
    pub link: String,
    pub notation: Notation,
}

impl TryFrom<&schema::A> for Placeholder {
    type Error = anyhow::Error;

    fn try_from(a: &schema::A) -> Result<Self> {
        let link = a
            .link
            .clone()
            .context("asmtemplate placeholder missing link attribute")?;
        let notation = a.char_data.parse()?;
        Ok(Self { link, notation })
    }
}

/// Assembly-source notation for an asmtemplate placeholder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notation {
    /// A bracketed assembler symbol.
    Symbol(Symbol),
    /// Bare literal text.
    Literal(String),
}

/// The assembler symbol a bracketed placeholder names.
///
/// For example: `<Xd>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol(String);

impl Symbol {
    /// The symbol `<name>`.
    ///
    /// Provide `name` without its brackets: `Xd` for `<Xd>`. May provide
    /// alternatives, e.g. `Xd|SP`. Errors if any alternative is empty.
    pub fn new(name: &str) -> Result<Self> {
        if name.split('|').any(str::is_empty) {
            bail!("symbol has an empty alternative: {name:?}");
        }
        Ok(Self(name.to_string()))
    }

    /// The symbol's name.
    pub fn name(&self) -> &str {
        &self.0
    }

    /// The spellings the symbol admits.
    ///
    /// Returned in source order: `<Xd|SP>` has alternatives `Xd` then `SP`.
    pub fn alternatives(&self) -> impl Iterator<Item = &str> {
        self.0.split('|')
    }

    /// The first of the symbol's alternatives.
    pub fn first_alternative(&self) -> &str {
        self.alternatives()
            .next()
            .expect("a split yields at least one piece")
    }
}

impl FromStr for Symbol {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        let name = s
            .strip_prefix('<')
            .with_context(|| format!("placeholder notation missing opening bracket: {s:?}"))?
            .strip_suffix('>')
            .with_context(|| format!("placeholder notation missing closing bracket: {s:?}"))?;
        Self::new(name).with_context(|| format!("placeholder notation {s:?}"))
    }
}

impl fmt::Display for Symbol {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{}>", self.0)
    }
}

impl FromStr for Notation {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s.starts_with('<') {
            return Ok(Self::Symbol(s.parse()?));
        }
        if s.ends_with('>') {
            bail!("placeholder notation missing opening bracket: {s:?}");
        }
        Ok(Self::Literal(s.to_string()))
    }
}

impl fmt::Display for Notation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Symbol(symbol) => write!(f, "{symbol}"),
            Self::Literal(s) => write!(f, "{s}"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Explanation {
    pub encoding_names: Vec<String>,
    pub link: String,
    /// Parsed `encodedin`. `None` if the placeholder is not tied to
    /// a bit field (the source carries an empty `encodedin`).
    pub encodedin: Option<EncodedIn>,
    pub kind: ExplanationKind,
}

#[derive(Debug, Clone)]
pub enum ExplanationKind {
    Account(Account),
    Definition(Definition),
}

/// Explanation body describing an encoded field in prose.
///
/// Lifted from the XML `<account>` element's `<intro>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub prose: Prose,
}

/// Prose as a sequence of block-level elements: paragraphs, inline
/// content, notes, and lists.
///
/// Lifted from an MRA `<intro>` (or any element with the same prose
/// content model).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prose {
    pub blocks: Vec<Block>,
}

impl Prose {
    /// Plain-text rendering, blocks joined by a single space.
    pub fn text(&self) -> String {
        self.blocks
            .iter()
            .map(Block::text)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A block-level element of prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A paragraph.
    Para(Inline),
    /// A run of inline content.
    Inline(Inline),
    /// A note, holding nested prose.
    Note(Prose),
    /// A list.
    List(List),
}

impl Block {
    /// A run of inline content holding `text`.
    fn inline(text: &str) -> Self {
        Self::Inline(Inline {
            spans: vec![Span::Text(text.to_string())],
        })
    }

    fn text(&self) -> String {
        match self {
            Self::Para(inline) | Self::Inline(inline) => inline.text(),
            Self::Note(prose) => prose.text(),
            Self::List(list) => list.text(),
        }
    }
}

/// A run of inline spans: the content of a paragraph or list item, and
/// the inline-level analogue of [`Prose`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inline {
    pub spans: Vec<Span>,
}

impl Inline {
    /// Plain-text rendering: span text concatenated with no separator.
    pub fn text(&self) -> String {
        self.spans.iter().map(Span::text).collect()
    }
}

/// A list. The XML `type` selects the shape: an unordered list of
/// content, or a parameter list pairing each item's `<param>` value
/// with its content.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum List {
    /// `type="unordered"`: items are inline content.
    Unordered(Vec<Inline>),
    /// `type="param"`: each item pairs a parameter value with content.
    Param(Vec<ParamItem>),
}

impl List {
    fn text(&self) -> String {
        match self {
            Self::Unordered(items) => items.iter().map(Inline::text).collect::<Vec<_>>().join(" "),
            Self::Param(items) => items
                .iter()
                .map(ParamItem::text)
                .collect::<Vec<_>>()
                .join(" "),
        }
    }
}

/// One item of a parameter list: the `<param>` value and the content
/// it labels, both lifted as inline prose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamItem {
    pub param: Inline,
    pub content: Inline,
}

impl ParamItem {
    fn text(&self) -> String {
        format!("{}: {}", self.param.text(), self.content.text())
    }
}

/// An inline span of prose, tagged by its source markup. Each carries
/// raw text; classification and parsing belong to specgen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    /// Bare character data.
    Text(String),
    /// A reference to an encoding field bit, e.g. `option<0>`.
    Field(String),
    /// A literal value, e.g. `#0`.
    Value(String),
    /// Syntax or an ASL expression, e.g. `128 - UInt("immh:immb")`.
    Syntax(String),
    /// A cross-reference.
    Xref(Xref),
    /// A hexadecimal literal, e.g. `0xFFFF0000`.
    HexNumber(String),
    /// A binary literal, e.g. `0b1111`.
    BinaryNumber(String),
    /// An instruction mnemonic, e.g. `HINT`.
    Instruction(String),
    /// An architecturally defined word, e.g. `UNKNOWN`.
    ArmDefinedWord(String),
}

impl Span {
    fn text(&self) -> &str {
        match self {
            Self::Text(s)
            | Self::Field(s)
            | Self::Value(s)
            | Self::Syntax(s)
            | Self::HexNumber(s)
            | Self::BinaryNumber(s)
            | Self::Instruction(s)
            | Self::ArmDefinedWord(s) => s,
            Self::Xref(xref) => &xref.text,
        }
    }
}

/// A cross-reference span: its rendered text and `linkend`, an XML
/// IDREF to the target's `id` (an instruction section or manual entry,
/// e.g. `CHDBGEIB`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Xref {
    pub text: String,
    pub linkend: String,
}

/// ASL source: a piece of pseudocode, and the code-level analogue of
/// [`Prose`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pseudocode {
    pub spans: Vec<CodeSpan>,
}

impl Pseudocode {
    /// Plain-text rendering: span text concatenated with no separator.
    pub fn text(&self) -> String {
        self.spans.iter().map(CodeSpan::text).collect()
    }
}

/// A span of pseudocode, tagged by its source markup. Each carries the
/// source text it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeSpan {
    /// Bare character data.
    Text(String),
    /// An identifier declared elsewhere.
    Ref(CodeRef),
    /// An identifier at its own declaration.
    Def(CodeRef),
}

impl CodeSpan {
    fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            Self::Ref(code_ref) | Self::Def(code_ref) => &code_ref.text,
        }
    }
}

/// An identifier span: its source text and `link`, the name the MRA gives
/// its declaration, formed from the kind of declaration and its overload
/// index (e.g. `accessor_X_2`). Unlike [`Xref`], it names pseudocode
/// rather than a document section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeRef {
    pub text: String,
    pub link: String,
}

/// Explanation body for an encoded field whose values are
/// enumerated, listing each alternative the field may take in
/// source order. Lifted from the XML `<definition>` element.
#[derive(Debug, Clone)]
pub struct Definition {
    /// The prose before the table's rows.
    pub intro: Prose,
    /// Names of the fields the table is keyed on.
    pub fields: Vec<String>,
    pub cases: Vec<Case>,
    /// The prose after the table's rows, such as `PRFM`'s "For other
    /// encodings of the "Rt" field, use `<imm5>`."
    pub after: Option<Inline>,
}

/// One row of the definition's value table.
#[derive(Debug, Clone, PartialEq)]
pub struct Case {
    pub patterns: Vec<Mask>,
    pub symbol: CaseSymbol,
}

/// The symbol cell of a value-table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CaseSymbol {
    /// The bit pattern has no architecturally defined value; a
    /// decoder must treat it as unallocated. Labelled `RESERVED`
    /// in the value table.
    Reserved,
    /// The field's symbolic form for this bit pattern: a mnemonic,
    /// arrangement specifier, immediate literal, or ASL-expression
    /// text, depending on the iclass.
    Symbol(String),
    /// Several alternative spellings for one bit pattern, in source
    /// order, lifted from a `|`-separated cell such as `LSL|UXTX`.
    /// Higher layers choose which spelling to use.
    Alternatives(Vec<String>),
}

impl TryFrom<&schema::Explanation> for Explanation {
    type Error = anyhow::Error;

    fn try_from(explanation: &schema::Explanation) -> Result<Self> {
        let encoding_names: Vec<String> = explanation
            .enclist
            .split(',')
            .map(|s| s.trim().to_string())
            .collect();
        if encoding_names.iter().any(String::is_empty) {
            bail!(
                "explanation enclist contains empty name: {:?}",
                explanation.enclist
            );
        }
        let (kind, encodedin) = match (&explanation.account, &explanation.definition) {
            (Some(account), None) => (
                ExplanationKind::Account(account.try_into()?),
                parse_encodedin(&account.encodedin)?,
            ),
            (None, Some(definition)) => (
                ExplanationKind::Definition(definition.try_into()?),
                parse_encodedin(&definition.encodedin)?,
            ),
            (Some(_), Some(_)) => {
                bail!("explanation has both account and definition")
            }
            (None, None) => {
                bail!("explanation has neither account nor definition")
            }
        };
        Ok(Self {
            encoding_names,
            link: explanation.symbol.link.clone(),
            encodedin,
            kind,
        })
    }
}

fn parse_encodedin(s: &str) -> Result<Option<EncodedIn>> {
    if s.is_empty() {
        return Ok(None);
    }
    s.parse()
        .map(Some)
        .with_context(|| format!("parsing encodedin {s:?}"))
}

impl TryFrom<&schema::Account> for Account {
    type Error = anyhow::Error;

    fn try_from(account: &schema::Account) -> Result<Self> {
        Ok(Self {
            prose: (&account.intro).try_into()?,
        })
    }
}

impl TryFrom<&schema::Intro> for Prose {
    type Error = anyhow::Error;

    fn try_from(intro: &schema::Intro) -> Result<Self> {
        // An <intro> is either a single run of text or blocks.
        let blocks = match intro.content.as_slice() {
            [schema::IntroContent::CharData(text)] => vec![Block::inline(text)],
            content => content
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        };
        Ok(Self { blocks })
    }
}

impl TryFrom<&schema::Note> for Prose {
    type Error = anyhow::Error;

    fn try_from(note: &schema::Note) -> Result<Self> {
        let blocks = note
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Self { blocks })
    }
}

impl TryFrom<&schema::IntroContent> for Block {
    type Error = anyhow::Error;

    fn try_from(item: &schema::IntroContent) -> Result<Self> {
        Ok(match item {
            schema::IntroContent::Para(para) => Block::Para((&**para).try_into()?),
            schema::IntroContent::Note(note) => Block::Note((&**note).try_into()?),
            schema::IntroContent::List(list) => Block::List((&**list).try_into()?),
            // Serde drops the whitespace between blocks. Any text here is drift.
            schema::IntroContent::CharData(text) => {
                bail!("unexpected text among an intro's blocks: {text:?}")
            }
        })
    }
}

impl TryFrom<&schema::NoteContent> for Block {
    type Error = anyhow::Error;

    fn try_from(item: &schema::NoteContent) -> Result<Self> {
        Ok(match item {
            schema::NoteContent::Para(para) => Block::Para((&**para).try_into()?),
            schema::NoteContent::List(list) => Block::List((&**list).try_into()?),
        })
    }
}

impl TryFrom<&schema::List> for List {
    type Error = anyhow::Error;

    fn try_from(list: &schema::List) -> Result<Self> {
        match list.ty.as_str() {
            "unordered" => {
                let items = list
                    .listitem
                    .iter()
                    .map(|item| {
                        if item.param.is_some() {
                            bail!("unordered list item has an unexpected <param>");
                        }
                        (&item.content).try_into()
                    })
                    .collect::<Result<_>>()?;
                Ok(List::Unordered(items))
            }
            "param" => {
                let items = list
                    .listitem
                    .iter()
                    .map(|item| {
                        let Some(param) = &item.param else {
                            bail!("param list item is missing its <param>");
                        };
                        Ok(ParamItem {
                            param: param.try_into()?,
                            content: (&item.content).try_into()?,
                        })
                    })
                    .collect::<Result<_>>()?;
                Ok(List::Param(items))
            }
            other => bail!("unexpected list type: {other:?}"),
        }
    }
}

impl TryFrom<&schema::Para> for Inline {
    type Error = anyhow::Error;

    fn try_from(para: &schema::Para) -> Result<Self> {
        let spans = para
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Inline { spans })
    }
}

impl TryFrom<&schema::Param> for Inline {
    type Error = anyhow::Error;

    fn try_from(param: &schema::Param) -> Result<Self> {
        let spans = param
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Inline { spans })
    }
}

impl TryFrom<&schema::After> for Inline {
    type Error = anyhow::Error;

    fn try_from(after: &schema::After) -> Result<Self> {
        let spans = after
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Inline { spans })
    }
}

impl TryFrom<&schema::Content> for Inline {
    type Error = anyhow::Error;

    fn try_from(content: &schema::Content) -> Result<Self> {
        let spans = content
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Inline { spans })
    }
}

impl From<&schema::Xref> for Xref {
    fn from(xref: &schema::Xref) -> Self {
        Self {
            text: xref.char_data.clone(),
            linkend: xref.linkend.clone(),
        }
    }
}

/// Tag a paragraph's inline markup as a `Span`. Markup with no `Span`
/// representation bails, surfacing MRA drift rather than dropping it.
impl TryFrom<&schema::ParaContent> for Span {
    type Error = anyhow::Error;

    fn try_from(content: &schema::ParaContent) -> Result<Self> {
        Ok(match content {
            schema::ParaContent::CharData(text) => Span::Text(text.to_string()),
            schema::ParaContent::Field(field) => Span::Field(field.to_string()),
            schema::ParaContent::Value(value) => Span::Value(value.to_string()),
            schema::ParaContent::Syntax(syntax) => Span::Syntax(syntax.to_string()),
            schema::ParaContent::Xref(xref) => Span::Xref((&**xref).into()),
            schema::ParaContent::Hexnumber(hexnumber) => Span::HexNumber(hexnumber.to_string()),
            schema::ParaContent::Binarynumber(number) => Span::BinaryNumber(number.to_string()),
            schema::ParaContent::Instruction(instruction) => {
                Span::Instruction(instruction.to_string())
            }
            schema::ParaContent::ArmDefinedWord(word) => Span::ArmDefinedWord(word.to_string()),
            other => bail!("unexpected markup in paragraph prose: {other:?}"),
        })
    }
}

/// Tag list-item inline markup as a `Span`. Markup with no `Span`
/// representation bails, surfacing MRA drift rather than dropping it.
impl TryFrom<&schema::ContentContent> for Span {
    type Error = anyhow::Error;

    fn try_from(content: &schema::ContentContent) -> Result<Self> {
        Ok(match content {
            schema::ContentContent::CharData(text) => Span::Text(text.to_string()),
            schema::ContentContent::Value(value) => Span::Value(value.to_string()),
            schema::ContentContent::Syntax(syntax) => Span::Syntax(syntax.to_string()),
            schema::ContentContent::Xref(xref) => Span::Xref((&**xref).into()),
            schema::ContentContent::Hexnumber(hexnumber) => Span::HexNumber(hexnumber.to_string()),
            schema::ContentContent::Binarynumber(number) => Span::BinaryNumber(number.to_string()),
            schema::ContentContent::Instruction(instruction) => {
                Span::Instruction(instruction.to_string())
            }
            schema::ContentContent::ArmDefinedWord(word) => Span::ArmDefinedWord(word.to_string()),
            other => bail!("unexpected markup in list content: {other:?}"),
        })
    }
}

/// Tag a param value's inline markup as a `Span`. The `<param>` content
/// model admits only character data and hexadecimal literals.
impl TryFrom<&schema::ParamContent> for Span {
    type Error = anyhow::Error;

    fn try_from(content: &schema::ParamContent) -> Result<Self> {
        Ok(match content {
            schema::ParamContent::CharData(text) => Span::Text(text.to_string()),
            schema::ParamContent::Hexnumber(hexnumber) => Span::HexNumber(hexnumber.to_string()),
        })
    }
}

/// Tag a closing statement's inline markup as a `Span`. The `<after>`
/// content model admits only character data and binary literals.
impl TryFrom<&schema::AfterContent> for Span {
    type Error = anyhow::Error;

    fn try_from(content: &schema::AfterContent) -> Result<Self> {
        Ok(match content {
            schema::AfterContent::CharData(text) => Span::Text(text.to_string()),
            schema::AfterContent::Binarynumber(number) => Span::BinaryNumber(number.to_string()),
        })
    }
}

impl TryFrom<&schema::Pstext> for Pseudocode {
    type Error = anyhow::Error;

    fn try_from(pstext: &schema::Pstext) -> Result<Self> {
        let spans = pstext
            .content
            .iter()
            .map(TryInto::try_into)
            .collect::<Result<_>>()?;
        Ok(Pseudocode { spans })
    }
}

/// Tag pseudocode markup as a `CodeSpan`. The `<pstext>` content model
/// admits character data, references and definition anchors.
impl TryFrom<&schema::PstextContent> for CodeSpan {
    type Error = anyhow::Error;

    fn try_from(content: &schema::PstextContent) -> Result<Self> {
        Ok(match content {
            schema::PstextContent::CharData(text) => CodeSpan::Text(text.to_string()),
            schema::PstextContent::A(a) => CodeSpan::Ref((&**a).try_into()?),
            schema::PstextContent::Anchor(anchor) => CodeSpan::Def((&**anchor).into()),
        })
    }
}

impl From<&schema::Anchor> for CodeRef {
    fn from(anchor: &schema::Anchor) -> Self {
        Self {
            text: anchor.char_data.clone(),
            link: anchor.link.clone(),
        }
    }
}

impl TryFrom<&schema::A> for CodeRef {
    type Error = anyhow::Error;

    fn try_from(a: &schema::A) -> Result<Self> {
        let link = a
            .link
            .clone()
            .with_context(|| format!("pseudocode link `{}` has no target", a.char_data))?;
        // Every pseudocode link resolves into the shared library, so the file
        // distinguishes nothing and is checked rather than lifted.
        if a.file.as_deref() != Some(xml::SHARED_PSEUDOCODE_FILE) {
            bail!("pseudocode link `{link}` resolves into {:?}", a.file);
        }
        Ok(Self {
            text: a.char_data.clone(),
            link,
        })
    }
}

impl TryFrom<&schema::Definition> for Definition {
    type Error = anyhow::Error;

    fn try_from(definition: &schema::Definition) -> Result<Self> {
        let table = &definition.table;
        if table.class.as_deref() != Some("valuetable") {
            bail!(
                "definition table class should be valuetable, got {:?}",
                table.class
            );
        }
        let tbody = &table.tgroup.tbody;
        if !tbody.tr.is_empty() {
            bail!("definition tbody uses newer <tr>/<td> form, expected <row>/<entry>");
        }

        // Read the fields the table is keyed on from its header.
        let header = table
            .tgroup
            .thead
            .row
            .as_ref()
            .context("definition valuetable has no header row")?;
        let fields: Vec<String> = cell_texts_of_class(header, "bitfield")?
            .into_iter()
            .map(str::to_string)
            .collect();

        // Read each row, checking it has one pattern per keyed field.
        let mut cases = Vec::new();
        for row in &tbody.row {
            let case = Case::try_from(row).context("definition valuetable rows")?;
            if case.patterns.len() != fields.len() {
                bail!(
                    "valuetable row has {} patterns for the fields {}",
                    case.patterns.len(),
                    fields.join(", ")
                );
            }
            cases.push(case);
        }

        let intro = Prose::try_from(&definition.intro)?;
        let after = definition
            .after
            .as_ref()
            .map(Inline::try_from)
            .transpose()?;
        Ok(Self {
            intro,
            fields,
            cases,
            after,
        })
    }
}

impl TryFrom<&schema::Row> for Case {
    type Error = anyhow::Error;

    fn try_from(row: &schema::Row) -> Result<Self> {
        let patterns = cell_texts_of_class(row, "bitfield")?
            .into_iter()
            .map(str::parse)
            .collect::<Result<_>>()?;
        let symbol = match cell_texts_of_class(row, "symbol")?.as_slice() {
            [symbol] => symbol_case(symbol)?,
            symbols => bail!(
                "valuetable row has {} symbol entries, expected one",
                symbols.len()
            ),
        };
        Ok(Self { patterns, symbol })
    }
}

/// The text of a row's cells of one class.
fn cell_texts_of_class<'a>(row: &'a schema::Row, class: &str) -> Result<Vec<&'a str>> {
    let mut texts = Vec::new();
    for entry in &row.entry {
        if entry.class.as_deref() != Some(class) {
            continue;
        }
        let text = entry
            .char_data()
            .with_context(|| format!("valuetable {class} entry missing char data"))?
            .trim();
        if text.is_empty() {
            bail!("valuetable {class} entry is empty");
        }
        texts.push(text);
    }
    Ok(texts)
}

/// Classify a value-table symbol cell. `RESERVED` marks an unallocated
/// pattern; a `|`-separated cell lists alternative spellings, becoming
/// `Symbol` for one and `Alternatives` for two or more.
fn symbol_case(text: &str) -> Result<CaseSymbol> {
    if text == "RESERVED" {
        return Ok(CaseSymbol::Reserved);
    }
    let mut spellings = Vec::new();
    for part in text.split('|') {
        let part = part.trim();
        if part.is_empty() {
            bail!("value-table symbol has an empty alternative: {text:?}");
        }
        spellings.push(part.to_string());
    }
    Ok(if spellings.len() == 1 {
        CaseSymbol::Symbol(spellings[0].clone())
    } else {
        CaseSymbol::Alternatives(spellings)
    })
}

#[derive(Debug, Clone)]
pub struct FieldSettings {
    pub fields: Vec<FieldSetting>,
}

impl FieldSettings {
    pub fn merge(base: &Self, overlay: &Self) -> Result<Self> {
        let mut merged = base.clone();
        merged.overlay(overlay)?;
        Ok(merged)
    }

    /// Look up a field by name. Returns `None` if no field has the
    /// given name (anonymous bit-fields carry `name: None`).
    pub fn field(&self, name: &str) -> Option<&FieldSetting> {
        self.fields
            .iter()
            .find(|fs| fs.field.name.as_deref() == Some(name))
    }

    pub fn overlay(&mut self, overlay: &Self) -> Result<()> {
        for overlay_setting in &overlay.fields {
            // Lookup corresponding field.
            let field_setting = self
                .fields
                .iter_mut()
                .find(|f| f.field == overlay_setting.field)
                .context("field not found")?;

            // Merge.
            field_setting.setting =
                Setting::merge(&field_setting.setting, &overlay_setting.setting)?;
        }
        Ok(())
    }
}

impl TryFrom<&[schema::BitField]> for FieldSettings {
    type Error = anyhow::Error;

    fn try_from(bit_fields: &[schema::BitField]) -> Result<Self> {
        Ok(Self {
            fields: bit_fields
                .iter()
                .map(TryInto::try_into)
                .collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct FieldSetting {
    pub field: Field,
    pub setting: Setting,
}

impl TryFrom<&schema::BitField> for FieldSetting {
    type Error = anyhow::Error;

    fn try_from(bit_field: &schema::BitField) -> Result<Self> {
        Ok(Self {
            field: bit_field.try_into()?,
            setting: bit_field.c.as_slice().try_into()?,
        })
    }
}

#[derive(Debug, Clone)]
pub enum Setting {
    Bits { bits: Vec<BitSetting> },
    Variable { width: usize, pattern: Pattern },
}

impl Setting {
    pub fn width(&self) -> usize {
        match self {
            Self::Bits { bits } => bits.len(),
            Self::Variable { width, .. } => *width,
        }
    }

    pub fn pattern(&self) -> Result<Pattern> {
        Ok(match self {
            Self::Bits { bits } => {
                // Check whether the bit settings contain negated bits. If so,
                // all of them should be.  For example, `ZNN` means `!= 011`.
                // Otherwise, interpret it as a positive mask.
                let first = bits.first().context("expected at least one bit setting")?;
                if first.negated().is_some() {
                    let negated = bits
                        .iter()
                        .filter_map(BitSetting::negated)
                        .collect::<Vec<_>>();
                    if negated.len() != bits.len() {
                        bail!("expected all bits to be negated");
                    }
                    Pattern::Not(Mask { bits: negated })
                } else {
                    Pattern::Mask(Mask {
                        bits: bits.iter().map(BitSetting::required_bit).collect(),
                    })
                }
            }
            Self::Variable { pattern, .. } => pattern.clone(),
        })
    }

    pub fn merge(base: &Self, overlay: &Self) -> Result<Self> {
        match (base, overlay) {
            (Self::Bits { bits: base_bits }, Self::Bits { bits: overlay_bits }) => {
                if base_bits.len() != overlay_bits.len() {
                    bail!("bit settings have different lengths");
                }
                let bits = zip(base_bits, overlay_bits)
                    .map(|(b, o)| BitSetting::merge(*b, *o))
                    .collect::<Result<_>>()?;
                Ok(Self::Bits { bits })
            }
            (Setting::Variable { width, pattern }, Setting::Bits { bits }) => {
                if *width != bits.len() {
                    bail!("bit settings have different lengths");
                }

                // Only allow merging into an any pattern.
                //
                // It could be possible to merge with a non-trivial pattern, but
                // that case does not arise in practice in the current spec.
                // Therefore we avoid it for now.
                if *pattern != Pattern::Any {
                    bail!("merge with non-trivial pattern");
                }

                Ok(overlay.clone())
            }
            _ => bail!("unexpected setting merge"),
        }
    }
}

impl TryFrom<&[schema::C]> for Setting {
    type Error = anyhow::Error;

    fn try_from(cells: &[schema::C]) -> Result<Self> {
        // Variable setting is a single cell with a span.
        if let [
            schema::C {
                colspan: Some(colspan),
                char_data,
            },
        ] = cells
        {
            let width = (*colspan).try_into()?;
            let constraint = match char_data {
                Some(s) => s.parse()?,
                None => Pattern::Any,
            };
            return Ok(Self::Variable {
                width,
                pattern: constraint,
            });
        }

        // Otherwise, treat as a sequence of bit settings.
        Ok(Self::Bits {
            bits: cells.iter().map(TryInto::try_into).collect::<Result<_>>()?,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BitSetting {
    /// Concrete zero value.
    Zero,
    /// Concrete one value.
    One,
    /// Should-be zero. Architecturally recommended 0, but a decoder accepts
    /// either value. Written `(0)` in the MRA.
    ShouldBeZero,
    /// Should-be one. Architecturally recommended 1, but a decoder accepts
    /// either value. Written `(1)` in the MRA.
    ShouldBeOne,
    /// Placeholder `x`. A placeholder means the value of the bit is expected to
    /// be set by an encoding in the same class.
    Placeholder,
    /// Negated setting, and this bit is not zero.
    NotZero,
    /// Negated setting, and this bit is not one.
    NotOne,
    /// No setting. This may mean the bit position is variable, or has been set
    /// at a prior stage of the encoding hierarchy.
    Empty,
}

impl TryFrom<&schema::C> for BitSetting {
    type Error = anyhow::Error;

    fn try_from(c: &schema::C) -> Result<Self> {
        match (c.colspan, c.char_data.as_deref()) {
            (None, Some(s)) => s.parse(),
            (Some(_), _) => bail!("bit setting should not have a colspan"),
            (None, None) => Ok(Self::Empty),
        }
    }
}

impl BitSetting {
    /// Bit value the decoder must enforce. Should-be bits return `Any`, since
    /// the decoder accepts either value.
    pub fn required_bit(&self) -> Bit {
        match self {
            BitSetting::Zero => Bit::Zero,
            BitSetting::One => Bit::One,
            BitSetting::ShouldBeZero
            | BitSetting::ShouldBeOne
            | BitSetting::Placeholder
            | BitSetting::NotZero
            | BitSetting::NotOne
            | BitSetting::Empty => Bit::Any,
        }
    }

    /// Bit value the encoder should emit. Should-be bits return their
    /// recommended value.
    pub fn canonical_bit(&self) -> Bit {
        match self {
            BitSetting::Zero | BitSetting::ShouldBeZero => Bit::Zero,
            BitSetting::One | BitSetting::ShouldBeOne => Bit::One,
            BitSetting::Placeholder
            | BitSetting::NotZero
            | BitSetting::NotOne
            | BitSetting::Empty => Bit::Any,
        }
    }

    pub fn negated(&self) -> Option<Bit> {
        match self {
            BitSetting::NotZero => Some(Bit::Zero),
            BitSetting::NotOne => Some(Bit::One),
            _ => None,
        }
    }

    pub fn merge(base: Self, sub: Self) -> Result<Self> {
        Ok(match (base, sub) {
            (base, sub) if base == sub => base,
            (BitSetting::Placeholder, BitSetting::Zero) => BitSetting::Zero,
            (BitSetting::Placeholder, BitSetting::One) => BitSetting::One,
            (base, BitSetting::Empty) => base,
            _ => bail!("unexpected bit setting merge"),
        })
    }
}

impl FromStr for BitSetting {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Ok(match s {
            "0" => Self::Zero,
            "1" => Self::One,
            "(0)" => Self::ShouldBeZero,
            "(1)" => Self::ShouldBeOne,
            "Z" => Self::NotZero,
            "N" => Self::NotOne,
            "x" => Self::Placeholder,
            _ => bail!("invalid bit setting: '{s}'"),
        })
    }
}

#[derive(Debug, Clone)]
pub struct RegDiagram {
    pub psname: Option<String>,
    pub field_settings: FieldSettings,
}

impl RegDiagram {
    /// The diagram's fields, in the order its boxes appear.
    pub fn fields(&self) -> impl Iterator<Item = &Field> {
        self.field_settings
            .fields
            .iter()
            .map(|setting| &setting.field)
    }
}

impl TryFrom<&schema::Regdiagram> for RegDiagram {
    type Error = anyhow::Error;

    fn try_from(diagram: &schema::Regdiagram) -> Result<Self, Self::Error> {
        Ok(Self {
            psname: diagram.psname.clone(),
            field_settings: diagram.bit_field.as_slice().try_into()?,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: Option<String>,
    pub high_bit: usize,
    pub width: usize,
}

impl Field {
    pub fn shift(&self) -> Result<usize> {
        let size = self.high_bit + 1;
        size.checked_sub(self.width)
            .context("field width too large")
    }

    pub fn mask(&self) -> Result<u32> {
        let width = self.width.try_into()?;
        Ok(1u32.checked_shl(width).context("field width too large")? - 1)
    }
}

impl TryFrom<&schema::BitField> for Field {
    type Error = anyhow::Error;

    fn try_from(bit_field: &schema::BitField) -> Result<Self, Self::Error> {
        Ok(Self {
            name: bit_field.name.clone(),
            high_bit: bit_field.hibit.try_into()?,
            width: bit_field.width.unwrap_or(1).try_into()?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct DocVars {
    pub docvars: Vec<DocVar>,
}

impl DocVars {
    pub fn get(&self, key: &str) -> Option<&str> {
        self.docvars
            .iter()
            .find(|doc_var| doc_var.key == key)
            .map(|doc_var| doc_var.value.as_str())
    }
}

impl From<&schema::Docvars> for DocVars {
    fn from(docvars: &schema::Docvars) -> Self {
        Self {
            docvars: docvars.docvar.iter().map(Into::into).collect(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct DocVar {
    pub key: String,
    pub value: String,
}

impl From<&schema::Docvar> for DocVar {
    fn from(docvar: &schema::Docvar) -> Self {
        Self {
            key: docvar.key.clone(),
            value: docvar.value.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbol_case_splits_alternatives() {
        assert_eq!(symbol_case("RESERVED").unwrap(), CaseSymbol::Reserved);
        assert_eq!(
            symbol_case("UXTB").unwrap(),
            CaseSymbol::Symbol("UXTB".to_string())
        );
        assert_eq!(
            symbol_case("LSL|UXTX").unwrap(),
            CaseSymbol::Alternatives(vec!["LSL".to_string(), "UXTX".to_string()])
        );
        assert!(symbol_case("LSL|").is_err());
    }

    fn prose(xml: &str) -> Prose {
        let intro: schema::Intro = quick_xml::de::from_str(xml).unwrap();
        Prose::try_from(&intro).unwrap()
    }

    #[test]
    fn para_preserves_inline_whitespace() {
        // Whitespace around inline markup is preserved, so the flattened
        // prose reads correctly rather than running words together.
        let prose = prose(
            r"<intro><para>When <field>option&lt;0&gt;</field> is set to 0, this is X.</para></intro>",
        );
        assert_eq!(
            prose.blocks,
            vec![Block::Para(Inline {
                spans: vec![
                    Span::Text("When ".to_string()),
                    Span::Field("option<0>".to_string()),
                    Span::Text(" is set to 0, this is X.".to_string()),
                ],
            })]
        );
        assert_eq!(prose.text(), "When option<0> is set to 0, this is X.");
    }

    #[test]
    fn lifts_lone_text() {
        // `ADD_64_addsub_ext`'s `<R>` introduces its value table with no `<para>`.
        let prose = prose(r"<intro>Is a width specifier, </intro>");
        assert_eq!(
            prose.blocks,
            vec![Block::Inline(Inline {
                spans: vec![Span::Text("Is a width specifier, ".to_string())],
            })]
        );
        assert_eq!(prose.text(), "Is a width specifier, ");
    }

    #[test]
    fn rejects_text_among_blocks() {
        let xml = r"<intro><para>One paragraph.</para>Bare text.</intro>";
        let intro: schema::Intro = quick_xml::de::from_str(xml).unwrap();
        assert!(Prose::try_from(&intro).is_err());
    }

    #[test]
    fn asmtemplate_preserves_blank_run() {
        // `B_only_condbranch` separates its two placeholders with a text run
        // of only spaces, which is kept as written.
        let xml = r#"<asmtemplate><text>B.</text><a link="cond_option">&lt;cond&gt;</a><text>  </text><a link="imm19_offset">&lt;label&gt;</a></asmtemplate>"#;
        let template: schema::Asmtemplate = quick_xml::de::from_str(xml).unwrap();
        let template = Asmtemplate::try_from(&template).unwrap();
        assert_eq!(template.to_string(), "B.<cond>  <label>");
    }

    #[test]
    fn tags_syntax_and_xref() {
        let prose = prose(
            r#"<intro><para>Is <syntax>128 - UInt(&quot;immh:immb&quot;)</syntax>, see <xref linkend="CHDBGEIB">Logical</xref>.</para></intro>"#,
        );
        let Block::Para(inline) = &prose.blocks[0] else {
            panic!("expected a paragraph");
        };
        assert!(
            inline
                .spans
                .contains(&Span::Syntax(r#"128 - UInt("immh:immb")"#.to_string()))
        );
        assert!(inline.spans.contains(&Span::Xref(Xref {
            text: "Logical".to_string(),
            linkend: "CHDBGEIB".to_string(),
        })));
    }

    #[test]
    fn param_list_pairs_param_with_content() {
        let prose = prose(
            r#"<intro><list type="param"><listitem><param>0</param><content>If it updates memory.</content></listitem><listitem><param>1</param><content>If it fails.</content></listitem></list></intro>"#,
        );
        assert_eq!(
            prose.blocks,
            vec![Block::List(List::Param(vec![
                ParamItem {
                    param: Inline {
                        spans: vec![Span::Text("0".to_string())],
                    },
                    content: Inline {
                        spans: vec![Span::Text("If it updates memory.".to_string())],
                    },
                },
                ParamItem {
                    param: Inline {
                        spans: vec![Span::Text("1".to_string())],
                    },
                    content: Inline {
                        spans: vec![Span::Text("If it fails.".to_string())],
                    },
                },
            ]))]
        );
        assert_eq!(prose.text(), "0: If it updates memory. 1: If it fails.");
    }
}
