//! The ISA specification derived from the standards.
//!
//! Each instruction becomes an entry. Its encoding has one segment per field,
//! fixed where the instruction fixes the field and variable where it does not,
//! and its IR has one operand per variable field. The operands come in the
//! order the instruction's statement names them, or in layout order where its
//! description is a note.

use anyhow::{Context as _, Result, bail};
use bpf_iana::spec::{Constraint, Description, Instruction};
use heck::ToUpperCamelCase;
use isaspec::{
    Bounded, Encoding, EncodingField, Entry, FieldType, FixedPattern, FixedSlice, FreePattern,
    Module, Primitive, Segment, Specification, StructType, Type, WordWidth,
};

use crate::decode_tree::build_decode_tree;
use crate::layout::{self, Field, FieldKind};
use crate::mapping;
use crate::naming::Tables;
use crate::standards::Standards;
use crate::transcribed;

/// The name of the register operand type.
pub(crate) const REGISTER_TYPE_NAME: &str = "Reg";

/// The name of the register type's one field.
pub(crate) const REGISTER_INDEX_NAME: &str = "index";

/// A field the instruction leaves free, and the operand that fills it.
#[derive(Debug)]
pub struct Operand {
    pub field: Field,
    /// The operand's name in the IR.
    pub name: String,
    pub ty: FieldType,
}

/// Build the specification from BPF standards.
pub fn build(standards: &Standards) -> Result<Specification> {
    let tables = Tables::from_document(&standards.document)?;
    let mut entries = Vec::new();
    let mut mappings = vec![mapping::support_mappings()?];
    for instruction in &instructions(standards, &tables)? {
        let name = tables.encoding_name(instruction)?;
        let operands = operands(instruction).with_context(|| format!("entry {name}"))?;
        let class = &tables.class_of(instruction)?.name;
        let entry = compose_entry(name, instruction, class, &operands)?;
        mappings.push(mapping::encoding_mapping(&entry, &operands)?);
        entries.push(entry);
    }
    let decode_tree = build_decode_tree(&entries, &tables)?;
    let module = Module {
        word_width: WordWidth::try_from(layout::WORD_WIDTH)?,
        types: vec![register_type()?],
        entries,
        decode_tree,
    };
    Ok(Specification {
        module,
        mappings,
        syntax: None,
    })
}

/// Every instruction the standards define: those the registry lists, then
/// those RFC 9669 defines outside its appendix.
fn instructions(standards: &Standards, tables: &Tables) -> Result<Vec<Instruction>> {
    let mut instructions = standards.registry.clone();
    instructions.extend(transcribed::sign_extending_loads(tables)?);
    Ok(instructions)
}

/// The type a register operand takes.
fn register_type() -> Result<Type> {
    Ok(Type::Struct(StructType {
        name: REGISTER_TYPE_NAME.to_string(),
        fields: vec![isaspec::Field {
            name: REGISTER_INDEX_NAME.to_string(),
            ty: FieldType::Primitive(register_index_type()?.into()),
        }],
    }))
}

/// The type of a register index.
fn register_index_type() -> Result<Bounded> {
    Bounded::new(Field::SRC_REG.width, layout::MAX_REGISTER)
}

/// Compose the entry for one instruction.
fn compose_entry(
    name: String,
    instruction: &Instruction,
    class: &str,
    operands: &[Operand],
) -> Result<Entry> {
    let encoding = encoding_layout(instruction, class).with_context(|| format!("entry {name}"))?;
    let ir = compose_ir(&name, operands);
    Ok(Entry { name, encoding, ir })
}

/// A field and what the registry says it holds.
///
/// RFC 9669 Appendix A, "Initial BPF Instruction Set Values", in the
/// registry's columns:
///
/// ```text
/// +======+=======+====+====+========================+========+=======+
/// |opcode|src_reg|off-|imm |Description             |Groups  |Ref    |
/// |      |       |set |    |                        |        |       |
/// +======+=======+====+====+========================+========+=======+
///   ...
/// +------+-------+----+----+------------------------+--------+-------+
/// |0x07  |0x0    |0   |any |dst += imm              |base64  |RFC    |
/// |      |       |    |    |                        |        |9669,  |
/// |      |       |    |    |                        |        |Section|
/// |      |       |    |    |                        |        |4.1    |
/// +------+-------+----+----+------------------------+--------+-------+
///   ...
/// +------+-------+----+----+------------------------+--------+-------+
/// |0x0f  |any    |0   |0x00|dst += src              |base64  |RFC    |
/// |      |       |    |    |                        |        |9669,  |
/// |      |       |    |    |                        |        |Section|
/// |      |       |    |    |                        |        |4.1    |
/// +------+-------+----+----+------------------------+--------+-------+
///   ...
/// ```
///
/// The first fixes `src_reg` and leaves `imm` free, so its operands are `dst`
/// and `imm`; the second is the other way about, so `dst` and `src`.
struct ConstrainedField {
    field: Field,
    constraint: Constraint,
}

/// The four registry-constrained fields, least significant first.
///
/// The registry has no column for `dst_reg`, so the instruction's description
/// decides it: free where the statement names `dst`, and zero otherwise, as
/// in `goto +offset`.
fn constrained_fields(instruction: &Instruction) -> [ConstrainedField; 4] {
    // RFC 9669 Section 3.1: "the destination register number (0-10), unless
    // otherwise specified", and "Unused fields SHALL be cleared to zero."
    let dst_reg = match &instruction.description {
        Description::Statement(stmt) if stmt.fields().contains(&bpf_notation::Field::Dst) => {
            Constraint::Any
        }
        _ => Constraint::Fixed(0),
    };
    [
        ConstrainedField {
            field: Field::DST_REG,
            constraint: dst_reg,
        },
        ConstrainedField {
            field: Field::SRC_REG,
            constraint: instruction.src_reg,
        },
        ConstrainedField {
            field: Field::OFFSET,
            constraint: instruction.offset,
        },
        ConstrainedField {
            field: Field::IMM,
            constraint: instruction.imm,
        },
    ]
}

/// The layout of an instruction's word.
///
/// Most significant first: the four fields, then the opcode's parts as its
/// class divides them.
fn encoding_layout(instruction: &Instruction, class: &str) -> Result<Encoding> {
    let opcode = u64::from(instruction.opcode);
    let mut segments = Vec::new();
    for constrained in constrained_fields(instruction).into_iter().rev() {
        segments.push(match constrained.constraint {
            Constraint::Fixed(value) => fixed_segment(&constrained.field, u64::from(value))?,
            Constraint::Any => variable_segment(&constrained.field)?,
        });
    }
    for part in layout::opcode_parts(class)? {
        segments.push(fixed_segment(part, part.extract(opcode))?);
    }
    Ok(Encoding { segments })
}

/// A segment fixed to a value.
fn fixed_segment(field: &Field, value: u64) -> Result<Segment> {
    Ok(Segment::Fixed(FixedSlice {
        lsb: field.lsb,
        name: Some(field.name.to_string()),
        value: FixedPattern::new(value, field.width)
            .with_context(|| format!("field {}", field.name))?,
    }))
}

/// A segment left variable.
///
/// A register field's segment carries the register index's type.
fn variable_segment(field: &Field) -> Result<Segment> {
    Ok(Segment::Field(EncodingField {
        lsb: field.lsb,
        name: field.name.to_string(),
        value: FreePattern::any(field.width)?,
        declared_ty: match field.kind {
            FieldKind::Register => Some(register_index_type()?.into()),
            FieldKind::Value | FieldKind::Signed => None,
        },
    }))
}

/// The operands of one instruction, one per variable field, in the order its
/// description gives them.
fn operands(instruction: &Instruction) -> Result<Vec<Operand>> {
    // The fields the instruction leaves free, `dst` by its description.
    let free: Vec<Field> = constrained_fields(instruction)
        .into_iter()
        .filter(|constrained| constrained.constraint == Constraint::Any)
        .map(|constrained| constrained.field)
        .collect();

    // Order the free fields by the description.
    //
    // A statement must name every free field and no other. A note names none,
    // so its free fields come in layout order, least significant first.
    let ordered: Vec<Field> = match &instruction.description {
        Description::Statement(stmt) => stmt.fields().into_iter().map(layout_field).collect(),
        Description::Note(_) => free.clone(),
    };
    if ordered.len() != free.len() || ordered.iter().any(|field| !free.contains(field)) {
        bail!(
            "the description names {:?} where the instruction leaves {:?} free",
            field_names(&ordered),
            field_names(&free)
        );
    }
    ordered.iter().map(field_operand).collect()
}

/// The layout field a notation field names.
fn layout_field(field: bpf_notation::Field) -> Field {
    match field {
        bpf_notation::Field::Dst => Field::DST_REG,
        bpf_notation::Field::Src => Field::SRC_REG,
        bpf_notation::Field::Offset => Field::OFFSET,
        bpf_notation::Field::Imm => Field::IMM,
    }
}

/// The names of the fields, for a message.
fn field_names(fields: &[Field]) -> Vec<&'static str> {
    fields.iter().map(|field| field.name).collect()
}

/// The operand a free field carries.
///
/// A register field's operand drops the `_reg` and takes the register type.
/// A value field keeps its name and width. A signed field keeps its name,
/// width and sign.
fn field_operand(field: &Field) -> Result<Operand> {
    Ok(match field.kind {
        FieldKind::Register => Operand {
            field: *field,
            name: field.name.trim_end_matches("_reg").to_string(),
            ty: FieldType::Named(REGISTER_TYPE_NAME.to_string()),
        },
        FieldKind::Value => Operand {
            field: *field,
            name: field.name.to_string(),
            ty: FieldType::bits(field.width),
        },
        FieldKind::Signed => Operand {
            field: *field,
            name: field.name.to_string(),
            ty: Primitive::signed(field.width)?.into(),
        },
    })
}

/// The IR struct with one field per operand.
fn compose_ir(name: &str, operands: &[Operand]) -> StructType {
    let fields = operands
        .iter()
        .map(|operand| isaspec::Field {
            name: operand.name.clone(),
            ty: operand.ty.clone(),
        })
        .collect();
    StructType {
        name: name.to_upper_camel_case(),
        fields,
    }
}
