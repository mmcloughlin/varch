//! The specification derived from the registry and the document.
//!
//! The registry says which fields an instruction pins and the layout says
//! where each sits. A field the registry pins is a fixed segment. A field it
//! leaves free is an operand: a register field names a register, and an
//! offset or immediate carries a value. RFC 9669 Appendix A gives the
//! registry's initial values in the registry's own columns; these are the
//! two forms of ADD among its rows:
//!
//! ```text
//! +======+=======+====+====+========================+========+=======+
//! |opcode|src_reg|off-|imm |Description             |Groups  |Ref    |
//! |      |       |set |    |                        |        |       |
//! +======+=======+====+====+========================+========+=======+
//!   ...
//! +------+-------+----+----+------------------------+--------+-------+
//! |0x07  |0x0    |0   |any |dst += imm              |base64  |RFC    |
//! |      |       |    |    |                        |        |9669,  |
//! |      |       |    |    |                        |        |Section|
//! |      |       |    |    |                        |        |4.1    |
//! +------+-------+----+----+------------------------+--------+-------+
//!   ...
//! +------+-------+----+----+------------------------+--------+-------+
//! |0x0f  |any    |0   |0x00|dst += src              |base64  |RFC    |
//! |      |       |    |    |                        |        |9669,  |
//! |      |       |    |    |                        |        |Section|
//! |      |       |    |    |                        |        |4.1    |
//! +------+-------+----+----+------------------------+--------+-------+
//!   ...
//! ```
//!
//! The first pins `src_reg` and leaves `imm` free, so its operands are `dst`
//! and `imm`; the second is the other way about, so its operands are `dst`
//! and `src`.

use anyhow::{Context as _, Result};
use bpfiana::spec::{Constraint, Instruction};
use bpfrfc::spec::Document;
use heck::ToUpperCamelCase;
use isaspec::{
    BitPattern, DecodeTree, Encoding, Entry, FieldType, Module, Node, Primitive, Segment,
    StructType, Type, WordWidth,
};

use crate::layout::{self, Field};
use crate::name::Tables;

/// The name of the register operand's type.
const REG_TYPE: &str = "Reg";

/// The specification, with one entry per row the tables name.
pub fn module(registry: &[Instruction], document: &Document) -> Result<Module> {
    let tables = Tables::read(document)?;
    let mut entries = Vec::new();
    for instruction in registry {
        if let Some(name) = tables.encoding_name(instruction)? {
            entries.push(entry(name, instruction)?);
        }
    }
    // A placeholder decode tree.
    let decode_tree = DecodeTree {
        root: Node {
            fields: Vec::new(),
            edges: Vec::new(),
        },
    };
    Ok(Module {
        word_width: WordWidth::try_from(layout::WORD_WIDTH)?,
        types: vec![register_type()],
        entries,
        decode_tree,
    })
}

/// The type a register operand takes.
fn register_type() -> Type {
    Type::Struct(StructType {
        name: REG_TYPE.to_string(),
        fields: vec![isaspec::Field {
            name: "index".to_string(),
            ty: FieldType::Primitive(register_number_type()),
        }],
    })
}

/// The type of a register number.
fn register_number_type() -> Primitive {
    Primitive::bounded(Field::SRC_REG.width, layout::MAX_REGISTER)
}

/// The entry for one registry row.
fn entry(name: String, instruction: &Instruction) -> Result<Entry> {
    let encoding = encoding(instruction).with_context(|| format!("entry {name}"))?;
    let ir = StructType {
        name: name.to_upper_camel_case(),
        fields: operands(instruction),
    };
    Ok(Entry { name, encoding, ir })
}

/// A field and what the registry says it holds.
struct ConstrainedField {
    field: Field,
    constraint: Constraint,
}

/// The four registry-constrained fields in operand order.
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

/// The segments of an instruction's encoding.
///
/// Most significant first: the four fields, then the opcode's parts.
fn encoding(instruction: &Instruction) -> Result<Encoding> {
    let opcode = u64::from(instruction.opcode);
    let mut segments = Vec::new();
    for constrained in constrained_fields(instruction).into_iter().rev() {
        segments.push(match constrained.constraint {
            Constraint::Fixed(value) => fixed_segment(constrained.field, u64::from(value))?,
            Constraint::Any => variable_segment(constrained.field)?,
        });
    }
    for part in layout::OPCODE_PARTS {
        segments.push(fixed_segment(*part, part.extract(opcode))?);
    }
    Ok(Encoding { segments })
}

/// A segment fixed to a value.
fn fixed_segment(field: Field, value: u64) -> Result<Segment> {
    Ok(Segment {
        lsb: field.lsb,
        name: Some(field.name.to_string()),
        value: BitPattern::fixed(value, field.width)
            .with_context(|| format!("field {}", field.name))?,
        declared_ty: None,
    })
}

/// A segment left to the instruction.
fn variable_segment(field: Field) -> Result<Segment> {
    Ok(Segment {
        lsb: field.lsb,
        name: Some(field.name.to_string()),
        value: BitPattern::any(field.width)?,
        declared_ty: field.is_register().then(register_number_type),
    })
}

/// One operand per field the row leaves free.
fn operands(instruction: &Instruction) -> Vec<isaspec::Field> {
    constrained_fields(instruction)
        .into_iter()
        .filter(|constrained| constrained.constraint == Constraint::Any)
        .map(|constrained| operand(constrained.field))
        .collect()
}

/// The operand a free field carries.
///
/// A register field's operand drops the `_reg` and takes the register type.
/// A value field keeps its name and width.
fn operand(field: Field) -> isaspec::Field {
    if field.is_register() {
        isaspec::Field {
            name: field.name.trim_end_matches("_reg").to_string(),
            ty: FieldType::Named(REG_TYPE.to_string()),
        }
    } else {
        isaspec::Field {
            name: field.name.to_string(),
            ty: FieldType::bits(field.width),
        }
    }
}
