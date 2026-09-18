//! Typed representation of the `isaspec` format.

use std::fmt::{self, Write};
use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Handle to an isaspec source tree on disk.
#[derive(Debug, Clone)]
pub struct Sources {
    dir: PathBuf,
}

impl Sources {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn spec_path(&self) -> PathBuf {
        self.dir.join("isa.json")
    }

    /// Directory containing per-encoding bidsl mappings.
    pub fn mappings_dir(&self) -> PathBuf {
        self.dir.join("mappings")
    }

    /// All `.bi` mapping files, tagged with their role, sorted by path.
    pub fn mapping_files(&self) -> Result<Vec<MappingFile>> {
        // Layout: each role's mappings live under `mappings/<role>/`.
        // Iterate the subdirectories of `mappings/` and parse each
        // name back to a role.
        let dir = self.mappings_dir();
        let mut files = Vec::new();
        let entries = fs::read_dir(&dir).with_context(|| format!("reading {}", dir.display()))?;
        for entry in entries {
            let path = entry
                .with_context(|| format!("listing {}", dir.display()))?
                .path();
            if !path.is_dir() {
                bail!(
                    "unexpected entry under {}: {}",
                    dir.display(),
                    path.display()
                );
            }
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .with_context(|| format!("non-UTF-8 subdirectory under {}", dir.display()))?;
            let role: MappingRole = name
                .parse()
                .with_context(|| format!("unrecognized mapping subdirectory {}", path.display()))?;
            files.extend(collect_bi(&path, role)?);
        }
        files.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(files)
    }

    /// Load and parse the spec [`Module`] from disk.
    pub fn module(&self) -> Result<Module> {
        let path = self.spec_path();
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Path to the semantics manifest.
    pub fn semantics_path(&self) -> PathBuf {
        self.dir.join("semantics.json")
    }

    /// Load and parse the [`Semantics`] manifest from disk.
    pub fn semantics(&self) -> Result<Semantics> {
        let path = self.semantics_path();
        let text =
            fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))
    }

    /// Write the [`Semantics`] manifest to disk.
    pub fn write_semantics(&self, semantics: &Semantics) -> Result<()> {
        let path = self.semantics_path();
        let mut text = serde_json::to_string_pretty(semantics)
            .context("serializing the semantics manifest")?;
        text.push('\n');
        fs::write(&path, text).with_context(|| format!("writing {}", path.display()))
    }
}

/// Manifest of the encodings semantics have been derived for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Semantics {
    pub derived_encodings: Vec<String>,
}

/// The kind of mappings a `.bi` file carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MappingRole {
    /// Shared sub-mappings used across multiple encodings.
    Support,
    /// Per-entry encode/decode mapping.
    Encoding,
}

impl FromStr for MappingRole {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "support" => Ok(Self::Support),
            "encoding" => Ok(Self::Encoding),
            _ => bail!("unknown mapping role: {s}"),
        }
    }
}

/// A `.bi` mapping file alongside its [`MappingRole`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappingFile {
    pub path: PathBuf,
    pub role: MappingRole,
}

fn collect_bi(dir: &Path, role: MappingRole) -> Result<Vec<MappingFile>> {
    let mut files = Vec::new();
    let entries = fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))?;
    for entry in entries {
        let path = entry
            .with_context(|| format!("listing {}", dir.display()))?
            .path();
        if path.is_file() && path.extension().is_some_and(|ext| ext == "bi") {
            files.push(MappingFile { path, role });
        }
    }
    Ok(files)
}

/// Bits in an instruction word.
///
/// A multiple of 8, from 8 to 64.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct WordWidth(u8);

impl WordWidth {
    /// A width of `bits`, if admissible.
    pub const fn new(bits: u8) -> Option<Self> {
        if bits != 0 && bits <= 64 && bits.is_multiple_of(8) {
            Some(Self(bits))
        } else {
            None
        }
    }

    /// The width in bits.
    pub const fn bits(self) -> u8 {
        self.0
    }

    /// Mask covering the whole word.
    pub const fn mask(self) -> u64 {
        // A right shift, since a left shift by 64 overflows.
        u64::MAX >> (64 - self.0 as u32)
    }
}

impl TryFrom<u8> for WordWidth {
    type Error = anyhow::Error;

    fn try_from(bits: u8) -> Result<Self> {
        Self::new(bits)
            .with_context(|| format!("word width is not a multiple of 8 bits from 8 to 64: {bits}"))
    }
}

impl From<WordWidth> for u8 {
    fn from(width: WordWidth) -> Self {
        width.0
    }
}

/// An ISA defined by its instruction word width, named types,
/// per-encoding entries, and the decode tree that dispatches a word to
/// an entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Module {
    pub word_width: WordWidth,
    pub types: Vec<Type>,
    pub entries: Vec<Entry>,
    pub decode_tree: DecodeTree,
}

/// A named IR type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Type {
    Struct(StructType),
    Enum(EnumType),
}

impl Type {
    /// The type's name, shared by both variants.
    pub fn name(&self) -> &str {
        match self {
            Self::Struct(s) => &s.name,
            Self::Enum(e) => &e.name,
        }
    }
}

/// A named struct. Used as a [`Type`] or inline as an [`Entry`]'s IR.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StructType {
    pub name: String,
    pub fields: Vec<Field>,
}

/// A named enum.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnumType {
    pub name: String,
    pub variants: Vec<String>,
}

/// One concrete instruction encoding: bit layout paired with an
/// IR shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub encoding: Encoding,
    pub ir: StructType,
}

/// Bit-level layout of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Encoding {
    pub segments: Vec<Segment>,
}

impl Encoding {
    /// Mask and value of the bits the encoding pins to a concrete
    /// value: `mask` covers every `0` or `1` bit, `value` carries
    /// the `1` bits.
    pub fn fixed(&self) -> Result<Fixed> {
        let mut fixed = Fixed::default();
        for seg in &self.segments {
            for (i, bit) in seg.value.bits().iter().rev().enumerate() {
                let shift = usize::from(seg.lsb) + i;
                let pos = u32::try_from(shift)
                    .ok()
                    .and_then(|s| 1u64.checked_shl(s))
                    .with_context(|| {
                        format!(
                            "segment lsb={} width={} runs past a 64-bit word",
                            seg.lsb,
                            seg.value.width(),
                        )
                    })?;
                match bit {
                    Bit::One => {
                        fixed.mask |= pos;
                        fixed.value |= pos;
                    }
                    Bit::Zero => fixed.mask |= pos,
                    // Should-be bits are decoder-tolerant: not in the mask.
                    Bit::Any | Bit::ShouldBeZero | Bit::ShouldBeOne => {}
                }
            }
        }
        Ok(fixed)
    }

    /// Named segments that carry an encoding field: a non-fixed run
    /// (operand bits, or a should-be field like a reserved register)
    /// with a name.
    pub fn variable_named_segments(&self) -> impl Iterator<Item = &Segment> {
        self.segments
            .iter()
            .filter(|s| s.is_variable() && s.name.is_some())
    }

    /// Look up a segment by name.
    pub fn segment(&self, name: &str) -> Option<&Segment> {
        self.segments
            .iter()
            .find(|segment| segment.name.as_deref() == Some(name))
    }
}

/// The fixed-bit footprint of an [`Encoding`].
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Fixed {
    /// Bits pinned to a concrete value.
    pub mask: u64,
    /// Concrete value of those bits.
    pub value: u64,
}

/// A single bit of a [`BitPattern`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bit {
    /// Pinned to `0`.
    Zero,
    /// Pinned to `1`.
    One,
    /// Unconstrained.
    Any,
    /// Should-be-zero: recommended value `0`, but a decoder must accept
    /// either value. Serialized as `z`.
    ShouldBeZero,
    /// Should-be-one: recommended value `1`, but a decoder must accept
    /// either value. Serialized as `u`.
    ShouldBeOne,
}

impl Bit {
    fn to_char(self) -> char {
        match self {
            Bit::Zero => '0',
            Bit::One => '1',
            Bit::Any => 'x',
            Bit::ShouldBeZero => 'z',
            Bit::ShouldBeOne => 'u',
        }
    }

    /// True iff the bit is pinned to a concrete value a decoder must
    /// enforce. Should-be bits are not fixed: a decoder tolerates either.
    fn is_fixed(self) -> bool {
        matches!(self, Bit::Zero | Bit::One)
    }
}

impl TryFrom<char> for Bit {
    type Error = anyhow::Error;

    fn try_from(c: char) -> Result<Self> {
        Ok(match c {
            '0' => Bit::Zero,
            '1' => Bit::One,
            'x' => Bit::Any,
            'z' => Bit::ShouldBeZero,
            'u' => Bit::ShouldBeOne,
            _ => bail!("invalid bit-pattern character: {c:?}"),
        })
    }
}

/// An MSB-first bit pattern, at most 64 bits wide.
///
/// One character per bit: `0`/`1` pin a bit, `x` leaves it unconstrained,
/// and `z`/`u` mark a should-be-zero/should-be-one bit (recommended value,
/// decoder-tolerant). It serializes as the bare string (e.g. `"100x"`,
/// `"1u0"`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitPattern {
    bits: Vec<Bit>,
}

impl BitPattern {
    /// Build a pattern from its bits, most-significant first.
    ///
    /// Errors if wider than 64 bits, the widest instruction word the
    /// format admits.
    pub fn from_bits(bits: Vec<Bit>) -> Result<Self> {
        if bits.len() > 64 {
            bail!("bit pattern wider than 64 bits: {}", bits.len());
        }
        Ok(Self { bits })
    }

    /// A pattern of `width` unconstrained bits.
    pub fn any(width: u8) -> Result<Self> {
        Self::from_bits(vec![Bit::Any; usize::from(width)])
    }

    /// A pattern of `width` bits fixed to `value`.
    ///
    /// Errors if `value` does not fit in `width` bits.
    pub fn fixed(value: u64, width: u8) -> Result<Self> {
        ensure!(width <= 64, "bit pattern wider than 64 bits: {width}");
        ensure!(
            width == 64 || value >> width == 0,
            "value {value:#x} does not fit in {width} bits"
        );
        let bits = (0..width)
            .rev()
            .map(|bit| {
                if (value >> bit) & 1 == 1 {
                    Bit::One
                } else {
                    Bit::Zero
                }
            })
            .collect();
        Self::from_bits(bits)
    }

    /// The bits, most-significant first.
    pub fn bits(&self) -> &[Bit] {
        &self.bits
    }

    /// Number of bits.
    pub fn width(&self) -> u8 {
        u8::try_from(self.bits.len()).expect("from_bits caps width at 64 bits")
    }

    /// True iff any bit is not fixed: unconstrained or should-be.
    pub fn is_variable(&self) -> bool {
        self.bits.iter().any(|b| !b.is_fixed())
    }

    /// Mask of fixed bits, LSB-aligned: `1` where `0`/`1`, `0` where
    /// `x` or a should-be bit.
    pub fn mask(&self) -> u64 {
        self.bits
            .iter()
            .fold(0, |mask, b| (mask << 1) | u64::from(b.is_fixed()))
    }

    /// Pinned values, LSB-aligned: the `1` bits only.
    pub fn value(&self) -> u64 {
        self.bits
            .iter()
            .fold(0, |value, b| (value << 1) | u64::from(*b == Bit::One))
    }

    /// The should-be footprint, LSB-aligned: `mask` marks the should-be
    /// bit positions and `value` carries their recommended values.
    /// `None` if no bit is should-be.
    pub fn should_be(&self) -> Option<Fixed> {
        let mut fixed = Fixed::default();
        for b in &self.bits {
            fixed.mask <<= 1;
            fixed.value <<= 1;
            match b {
                Bit::ShouldBeOne => {
                    fixed.mask |= 1;
                    fixed.value |= 1;
                }
                Bit::ShouldBeZero => fixed.mask |= 1,
                Bit::Zero | Bit::One | Bit::Any => {}
            }
        }
        if fixed.mask == 0 {
            return None;
        }
        Some(fixed)
    }
}

impl fmt::Display for BitPattern {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for b in &self.bits {
            f.write_char(b.to_char())?;
        }
        Ok(())
    }
}

impl FromStr for BitPattern {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        Self::from_bits(s.chars().map(Bit::try_from).collect::<Result<_>>()?)
    }
}

impl Serialize for BitPattern {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for BitPattern {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let s = String::deserialize(deserializer)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// A contiguous slice of an instruction encoding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Segment {
    /// LSB-based position of the slice's least-significant bit.
    pub lsb: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// MSB-first bit pattern. Its width is the slice width.
    pub value: BitPattern,
    /// The field's type in the encoding struct.
    ///
    /// A type is provided when the architecture imposes constraints
    /// that can be expressed with a refined type. If absent, the type
    /// defaults to an unconstrained bits field.
    #[serde(rename = "ty", default, skip_serializing_if = "Option::is_none")]
    pub declared_ty: Option<Primitive>,
}

impl Segment {
    /// True iff the segment has any non-fixed bit (unconstrained or
    /// should-be).
    pub fn is_variable(&self) -> bool {
        self.value.is_variable()
    }

    /// The field's type, defaulting to the bits the pattern spans.
    pub fn ty(&self) -> Primitive {
        self.declared_ty
            .clone()
            .unwrap_or_else(|| Primitive::bits(self.value.width()))
    }
}

/// A named field within a struct.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: FieldType,
}

/// A field's type: either by-name to a [`Type`] or an inline primitive.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum FieldType {
    Named(String),
    Primitive(Primitive),
}

impl FieldType {
    pub fn bits(width: u8) -> Self {
        Self::Primitive(Primitive::bits(width))
    }

    pub fn bounded(width: u8, max: u32) -> Self {
        Self::Primitive(Primitive::bounded(width, max))
    }
}

/// An inline primitive field type.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Primitive {
    Bits(Bits),
    Bounded(Bounded),
}

impl Primitive {
    pub fn bits(width: u8) -> Self {
        Self::Bits(Bits { width })
    }

    pub fn bounded(width: u8, max: u32) -> Self {
        Self::Bounded(Bounded { width, max })
    }
}

/// An unconstrained `width`-bit value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bits {
    pub width: u8,
}

/// A `width`-bit value constrained to `0..=max`; values above `max`
/// are architecturally undefined and rejected on decode.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounded {
    pub width: u8,
    pub max: u32,
}

/// A guarded partition tree mapping an instruction word to its entry.
///
/// Each [`Node`] routes on bit-slices to a [`Child`]; a [`Child::Leaf`]
/// names an [`Entry`]. The tree is pruned to the supported encodings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DecodeTree {
    pub root: Node,
}

/// A discriminating vertex: route on shared discriminators to a child.
///
/// Edges are pairwise disjoint and need not be exhaustive; unmatched
/// input is unsupported. The root has no enclosing region and so no
/// name; named regions are reached through a [`Child::Region`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// The discriminators tested, shared by every edge.
    pub fields: Vec<Discriminator>,
    pub edges: Vec<Edge>,
}

/// One disjoint route out of a [`Node`]: a per-discriminator guard and
/// the child it selects.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    /// One pattern per [`Node`] discriminator, in order.
    pub patterns: Vec<BitPattern>,
    pub child: Child,
}

/// What an [`Edge`] reaches: a named sub-region, a terminal encoding,
/// or an unallocated region.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Child {
    Region(Region),
    Leaf(Leaf),
    /// An architecturally unallocated region: the input is UNDEF.
    Unallocated,
}

/// A named region of the encoding space, such as `dpimm` or `log_imm`:
/// descend into its node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub name: String,
    pub node: Node,
}

/// A terminal: the input decodes to this [`Entry`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leaf {
    pub entry: String,
}

/// A named bit-field a node routes on, positioned by its
/// least-significant bit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Discriminator {
    /// The field tested, e.g. `op0` or `sf`.
    pub name: String,
    pub lsb: u8,
    pub width: u8,
}
