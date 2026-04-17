//! Derive [`isaspec`] entries from `aarchmrs` schema data.

use anyhow::{Context, Result, bail, format_err};
use heck::{ToSnakeCase, ToUpperCamelCase};
use indexmap::IndexMap;

use aarchmrs::{
    instructions::{
        InstructionEncodesetEncodeset, InstructionEncodesetEncodesetValuesItem,
        InstructionInstruction,
    },
    spec::{Encoding, Spec},
};
use isaspec::{
    ComplexType, EncodingField, Entry, FieldType, FixedBits, IrField, IrType, Module, SharedType,
    StructField,
};

/// Generate an [`isaspec::Module`] covering the hardcoded vertical-slice
/// encoding.
pub fn generate(spec: &Spec) -> Result<Module> {
    let inputs = slice_inputs();
    let types = inputs.shared_types();
    let entry = build_entry(spec, "ADD_64_addsub_shift", &inputs)?;
    Ok(Module {
        types,
        entries: vec![entry],
    })
}

/// Hand-authored Phase-1 inputs: shared IR types and the operand-to-IR
/// mapping for the vertical slice. Will be replaced by structural
/// derivation in a later phase.
struct SliceInputs {
    /// Operand placeholder (including angle brackets) to IR field name.
    operand_field_names: IndexMap<&'static str, &'static str>,
    /// Operand placeholder to shared IR type. Operands absent from this
    /// map default to `bits(N)` sized by the encoding field width.
    operand_named_types: IndexMap<&'static str, &'static str>,
}

impl SliceInputs {
    fn shared_types(&self) -> IndexMap<String, SharedType> {
        let mut types = IndexMap::new();
        types.insert(
            "Reg".to_string(),
            SharedType::Struct {
                fields: vec![StructField {
                    name: "index".to_string(),
                    ty: FieldType::Complex(ComplexType::Bits { width: 5 }),
                }],
            },
        );
        types.insert(
            "AddsubShiftOp".to_string(),
            SharedType::Enum {
                variants: vec!["LSL".into(), "LSR".into(), "ASR".into()],
            },
        );
        types
    }
}

fn slice_inputs() -> SliceInputs {
    SliceInputs {
        operand_field_names: IndexMap::from([
            ("<Xd>", "rd"),
            ("<Xn>", "rn"),
            ("<Xm>", "rm"),
            ("<shift>", "shift"),
            ("<amount>", "amount"),
        ]),
        operand_named_types: IndexMap::from([
            ("<Xd>", "Reg"),
            ("<Xn>", "Reg"),
            ("<Xm>", "Reg"),
            ("<shift>", "AddsubShiftOp"),
        ]),
    }
}

fn build_entry(spec: &Spec, name: &str, inputs: &SliceInputs) -> Result<Entry> {
    let encoding = spec
        .find_encoding(name)
        .with_context(|| format!("encoding {name} not found"))?;
    let composed = compose_encoding(encoding.encodesets())?;
    let ir_fields = build_ir_fields(&encoding, &composed.fields, inputs)?;
    Ok(Entry {
        encoding: name.to_string(),
        width: composed.width,
        fixed: composed.fixed,
        fields: composed.fields,
        ir: IrType {
            name: name.to_upper_camel_case(),
            fields: ir_fields,
        },
        mapping: format!("encdec_{}", name.to_snake_case()),
    })
}

struct ComposedEncoding {
    width: u8,
    fixed: Vec<FixedBits>,
    fields: Vec<EncodingField>,
}

/// Merge encodesets from root to leaf: for each bit position, the most
/// recent contribution wins. Adjacent fixed bits coalesce into single
/// [`FixedBits`] entries; variable fields with the same name coalesce into
/// single [`EncodingField`] entries.
fn compose_encoding<'a>(
    encodesets: impl Iterator<Item = &'a InstructionEncodesetEncodeset>,
) -> Result<ComposedEncoding> {
    let mut width: u8 = 0;
    // For each bit position, the current (value_char, field_name).
    let mut bits: Vec<Option<(char, Option<String>)>> = Vec::new();
    for encodeset in encodesets {
        let w = u8::try_from(encodeset.width).context("encodeset width overflow")?;
        if width == 0 {
            width = w;
            bits.resize(usize::from(w), None);
        } else if width != w {
            bail!("inconsistent encodeset widths ({width} vs {w})");
        }
        for value in &encodeset.values {
            apply_value(value, &mut bits)?;
        }
    }

    // Emit runs. A run continues as long as: same kind (fixed vs variable),
    // and for variable, same field name.
    let mut fixed = Vec::new();
    let mut fields = Vec::new();
    let mut lsb: usize = 0;
    while lsb < usize::from(width) {
        let start = lsb;
        let Some((value_char, field_name)) = bits[start].clone() else {
            bail!("bit {start} not set by any encodeset layer");
        };
        lsb += 1;
        while lsb < usize::from(width) {
            let Some((next_value, next_field)) = &bits[lsb] else {
                break;
            };
            let is_fixed = matches!(value_char, '0' | '1');
            let next_is_fixed = matches!(next_value, '0' | '1');
            if is_fixed != next_is_fixed {
                break;
            }
            if !is_fixed && field_name != *next_field {
                break;
            }
            lsb += 1;
        }
        let run_width = u8::try_from(lsb - start).expect("run width fits u8");
        if matches!(value_char, '0' | '1') {
            let mut value = String::with_capacity(usize::from(run_width));
            for pos in (start..lsb).rev() {
                let (c, _) = bits[pos].as_ref().expect("bit set");
                value.push(*c);
            }
            fixed.push(FixedBits {
                lsb: u8::try_from(start).expect("lsb fits u8"),
                width: run_width,
                value,
            });
        } else {
            let name = field_name.expect("variable bit has field name");
            fields.push(EncodingField {
                name,
                lsb: u8::try_from(start).expect("lsb fits u8"),
                width: run_width,
            });
        }
    }

    // Emit MSB-first so the layout reads top-to-bottom like a regdiagram.
    fixed.reverse();
    fields.reverse();
    Ok(ComposedEncoding {
        width,
        fixed,
        fields,
    })
}

/// Apply one encodeset value item to the bit map, overriding any earlier
/// contribution in the same range.
fn apply_value(
    item: &InstructionEncodesetEncodesetValuesItem,
    bits: &mut [Option<(char, Option<String>)>],
) -> Result<()> {
    let (start, width, raw, name) = match item {
        InstructionEncodesetEncodesetValuesItem::InstructionEncodesetBits(b) => (
            b.range.0.start,
            b.range.0.width,
            b.value.value.as_str(),
            None,
        ),
        InstructionEncodesetEncodesetValuesItem::InstructionEncodesetField(f) => (
            f.range.0.start,
            f.range.0.width,
            f.value.0.value.as_str(),
            Some(f.name.0.clone()),
        ),
        InstructionEncodesetEncodesetValuesItem::InstructionEncodesetShouldBeBits(s) => (
            s.range.0.start,
            s.range.0.width,
            s.value.value.as_str(),
            None,
        ),
    };
    let chars = parse_bit_literal(raw).with_context(|| format!("parse bit literal {raw:?}"))?;
    let width = usize::try_from(width).context("width overflow")?;
    let start = usize::try_from(start).context("start overflow")?;
    if chars.len() != width {
        bail!(
            "bit literal {raw:?} length {} does not match declared width {width}",
            chars.len()
        );
    }
    for (i, c) in chars.iter().enumerate() {
        let pos = start + i;
        if pos >= bits.len() {
            bail!("bit position {pos} exceeds encoding width {}", bits.len());
        }
        bits[pos] = Some((*c, name.clone()));
    }
    Ok(())
}

/// Strip the surrounding single quotes on an AARCHMRS bit literal
/// (`"'00001011'"` to `"00001011"`). The returned chars are in index order:
/// `chars[0]` is the LSB, `chars[n-1]` is the MSB.
fn parse_bit_literal(s: &str) -> Result<Vec<char>> {
    let inner = s
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        .ok_or_else(|| format_err!("bit literal must be wrapped in single quotes"))?;
    // AARCHMRS literals are written MSB-first; reverse so index 0 is the LSB.
    Ok(inner.chars().rev().collect())
}

/// Build the IR field list from the leaf's `_meta.encoded_in` operand map
/// and the hand-authored operand-to-type inputs.
fn build_ir_fields(
    encoding: &Encoding<'_>,
    composed_fields: &[EncodingField],
    inputs: &SliceInputs,
) -> Result<Vec<IrField>> {
    let encoded_in = extract_encoded_in(encoding.instruction)?;
    let mut ir_fields = Vec::new();
    for (operand, field_names) in &encoded_in {
        let ir_name = inputs
            .operand_field_names
            .get(operand.as_str())
            .ok_or_else(|| format_err!("no IR field name mapped for operand {operand:?}"))?
            .to_string();
        let ty = if let Some(type_name) = inputs.operand_named_types.get(operand.as_str()) {
            FieldType::Named((*type_name).to_string())
        } else {
            let width = sum_field_widths(field_names, composed_fields)
                .with_context(|| format!("compute raw-bits width for operand {operand:?}"))?;
            FieldType::Complex(ComplexType::Bits { width })
        };
        ir_fields.push(IrField { name: ir_name, ty });
    }
    Ok(ir_fields)
}

/// Extract `_meta.encoded_in` as operand -> list of encoding field names.
fn extract_encoded_in(inst: &InstructionInstruction) -> Result<IndexMap<String, Vec<String>>> {
    let meta = inst
        .meta
        .as_ref()
        .ok_or_else(|| format_err!("instruction missing `_meta`"))?;
    let encoded_in = meta
        .0
        .get("encoded_in")
        .and_then(|v| v.as_object())
        .ok_or_else(|| format_err!("`_meta.encoded_in` missing or not an object"))?;
    let mut out = IndexMap::new();
    for (operand, value) in encoded_in {
        let idents = value
            .as_array()
            .ok_or_else(|| format_err!("`_meta.encoded_in.{operand}` is not an array"))?;
        let mut names = Vec::with_capacity(idents.len());
        for item in idents {
            let v = item
                .get("value")
                .and_then(|v| v.as_str())
                .ok_or_else(|| format_err!("missing string `value` in {operand:?}"))?;
            names.push(v.to_string());
        }
        out.insert(operand.clone(), names);
    }
    Ok(out)
}

/// Sum widths of the named encoding fields.
fn sum_field_widths(names: &[String], fields: &[EncodingField]) -> Result<u8> {
    let mut total: u8 = 0;
    for name in names {
        let field = fields
            .iter()
            .find(|f| &f.name == name)
            .ok_or_else(|| format_err!("encoding field {name:?} not found"))?;
        total = total
            .checked_add(field.width)
            .ok_or_else(|| format_err!("field width overflow"))?;
    }
    Ok(total)
}
