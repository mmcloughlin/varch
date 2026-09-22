//! The ISA specification derived from the standards.
//!
//! Each registry row the tables name becomes an entry. Its encoding has one
//! segment per field, fixed where the row fixes the field and variable where
//! it does not, and its IR has one operand per variable field.

use anyhow::{Context as _, Result};
use bpf_iana::spec::{Constraint, Instruction};
use heck::ToUpperCamelCase;
use isaspec::{
    BitPattern, Bounded, Encoding, Entry, FieldType, Module, Segment, Specification, StructType,
    Type, WordWidth,
};

use crate::decode_tree::build_decode_tree;
use crate::layout::{self, Field, FieldKind};
use crate::mapping;
use crate::naming::Tables;
use crate::standards::Standards;

/// The name of the register operand type.
pub(crate) const REGISTER_TYPE_NAME: &str = "Reg";

/// The name of the register type's one field.
pub(crate) const REGISTER_INDEX_NAME: &str = "index";

/// A field the row leaves free, and the operand that fills it.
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
    for instruction in &standards.registry {
        if let Some(name) = tables.encoding_name(instruction)? {
            let operands = operands(instruction);
            let entry = compose_entry(name, instruction, &operands)?;
            mappings.push(mapping::encoding_mapping(&entry, &operands)?);
            entries.push(entry);
        }
    }
    let decode_tree = build_decode_tree(&entries, &tables)?;
    let module = Module {
        word_width: WordWidth::try_from(layout::WORD_WIDTH)?,
        types: vec![register_type()?],
        entries,
        decode_tree,
    };
    Ok(Specification { module, mappings })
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

/// Compose the entry for one registry row.
fn compose_entry(name: String, instruction: &Instruction, operands: &[Operand]) -> Result<Entry> {
    let encoding = encoding_layout(instruction).with_context(|| format!("entry {name}"))?;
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

/// The four registry-constrained fields in the order the arithmetic
/// descriptions write them.
///
/// RFC 9669 Section 3.1: "the destination register number (0-10), unless
/// otherwise specified (future instructions might reuse this field for other
/// purposes)". The registry has no column for it, so it is free on every
/// row.
fn constrained_fields(instruction: &Instruction) -> [ConstrainedField; 4] {
    [
        ConstrainedField {
            field: Field::DST_REG,
            constraint: Constraint::Any,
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

/// The instruction word's layout for one registry row.
///
/// Most significant first: the four fields, then the opcode's parts.
fn encoding_layout(instruction: &Instruction) -> Result<Encoding> {
    let opcode = u64::from(instruction.opcode);
    let mut segments = Vec::new();
    for constrained in constrained_fields(instruction).into_iter().rev() {
        segments.push(match constrained.constraint {
            Constraint::Fixed(value) => fixed_segment(&constrained.field, u64::from(value))?,
            Constraint::Any => variable_segment(&constrained.field)?,
        });
    }
    for part in Field::OPCODE_PARTS {
        segments.push(fixed_segment(part, part.extract(opcode))?);
    }
    Ok(Encoding { segments })
}

/// A segment fixed to a value.
fn fixed_segment(field: &Field, value: u64) -> Result<Segment> {
    Ok(Segment {
        lsb: field.lsb,
        name: Some(field.name.to_string()),
        value: BitPattern::fixed(value, field.width)
            .with_context(|| format!("field {}", field.name))?,
        declared_ty: None,
    })
}

/// A segment left variable.
///
/// A register field's segment carries the register index's type.
fn variable_segment(field: &Field) -> Result<Segment> {
    Ok(Segment {
        lsb: field.lsb,
        name: Some(field.name.to_string()),
        value: BitPattern::any(field.width)?,
        declared_ty: match field.kind {
            FieldKind::Register => Some(register_index_type()?.into()),
            FieldKind::Value => None,
        },
    })
}

/// The operands of one registry row, one per variable field.
fn operands(instruction: &Instruction) -> Vec<Operand> {
    constrained_fields(instruction)
        .into_iter()
        .filter(|constrained| constrained.constraint == Constraint::Any)
        .map(|constrained| field_operand(&constrained.field))
        .collect()
}

/// The operand a free field carries.
///
/// A register field's operand drops the `_reg` and takes the register type.
/// A value field keeps its name and width.
fn field_operand(field: &Field) -> Operand {
    match field.kind {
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
    }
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
