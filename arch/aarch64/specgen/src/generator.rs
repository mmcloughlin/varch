//! Generator that composes isaspec entries from MRA spec data.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use heck::ToUpperCamelCase;
use isaspec::{
    Encoding, Entry, EnumType, Field, FieldType, Module, Primitive, Segment, StructType, Type,
    WordWidth,
};
use mra::spec::{Class, FieldSetting, FieldSettings, InstFormSect, Spec};

use crate::convert::setting_pattern;
use crate::decode_tree::build_decode_tree;
use crate::operand::{
    BoundedImmediate, EnumOperand, ImmediateOperand, Operand, OperandKind, RegisterClass,
    RegisterOperand, SplitImmediate, classify_encoding,
};

/// AArch64 instructions are uniformly 32 bits.
const WORD_WIDTH: WordWidth = WordWidth::new(32).expect("32 is a valid word width");

/// Builds an [`isaspec::Module`] by composing entries from MRA data.
#[derive(Debug)]
pub struct Generator<'a> {
    spec: &'a Spec,
    types: Vec<Type>,
    entries: Vec<Entry>,
}

struct EncodingRef<'a> {
    inst_form_sect: &'a InstFormSect,
    class: &'a Class,
    encoding: &'a mra::spec::Encoding,
}

impl<'a> Generator<'a> {
    pub fn new(spec: &'a Spec) -> Self {
        Self {
            spec,
            types: Vec::new(),
            entries: Vec::new(),
        }
    }

    /// Compose the named encoding into a new entry.
    pub fn add_encoding(&mut self, name: &str) -> Result<()> {
        let target = self.find_encoding(name)?;
        let field_settings = FieldSettings::merge(
            &target.class.reg_diagram.field_settings,
            &target.encoding.field_settings,
        )
        .with_context(|| {
            format!(
                "merge encoding `{}` in class `{}`",
                target.encoding.name, target.class.id
            )
        })?;
        let operands = classify_encoding(target.inst_form_sect, target.encoding, &field_settings)?;
        let segment_types = segment_types(&operands);
        let encoding = encoding_layout(&field_settings, &segment_types)?;
        let ir = self.compose_ir(target.encoding, target.inst_form_sect, &operands)?;
        self.entries.push(Entry {
            name: target.encoding.name.clone(),
            encoding,
            ir,
        });
        Ok(())
    }

    /// Consume the generator and return the assembled module.
    pub fn build(self) -> Result<Module> {
        let encoding_names: Vec<&str> = self.entries.iter().map(|e| e.name.as_str()).collect();
        let decode_tree = build_decode_tree(self.spec, &encoding_names)?;
        Ok(Module {
            word_width: WORD_WIDTH,
            types: self.types,
            entries: self.entries,
            decode_tree,
        })
    }

    fn find_encoding(&self, name: &str) -> Result<EncodingRef<'a>> {
        let mut found = None;
        for ifs in &self.spec.inst_form_sects {
            for class in ifs.form.classes() {
                for encoding in &class.encodings {
                    if encoding.name == name {
                        if found.is_some() {
                            bail!("encoding `{name}` matched more than once");
                        }
                        found = Some(EncodingRef {
                            inst_form_sect: ifs,
                            class,
                            encoding,
                        });
                    }
                }
            }
        }
        found.with_context(|| format!("encoding `{name}` not found"))
    }

    fn compose_ir(
        &mut self,
        encoding: &mra::spec::Encoding,
        inst_form_sect: &InstFormSect,
        operands: &[Operand],
    ) -> Result<StructType> {
        let fields = operands
            .iter()
            .map(|operand| self.compose_field(operand, inst_form_sect))
            .filter_map(Result::transpose)
            .collect::<Result<_>>()?;
        Ok(StructType {
            name: ir_type_name(encoding),
            fields,
        })
    }

    fn compose_field(
        &mut self,
        operand: &Operand,
        inst_form_sect: &InstFormSect,
    ) -> Result<Option<Field>> {
        match &operand.kind {
            OperandKind::WidthSelector => Ok(None),
            kind => Ok(Some(Field {
                name: field_name(&operand.variable),
                ty: self.type_for_operand(kind.clone(), inst_form_sect)?,
            })),
        }
    }

    fn type_for_operand(
        &mut self,
        kind: OperandKind,
        inst_form_sect: &InstFormSect,
    ) -> Result<FieldType> {
        let ty = match kind {
            OperandKind::Register(RegisterOperand { class, index_bits }) => {
                register_type(class, index_bits)
            }
            OperandKind::Enum(EnumOperand { variants }) => enum_type(inst_form_sect, variants),
            OperandKind::SplitImmediate(SplitImmediate { name, fields }) => {
                Type::Struct(StructType {
                    name,
                    fields: fields
                        .into_iter()
                        .map(|field| Field {
                            name: field.name,
                            ty: FieldType::bits(field.width),
                        })
                        .collect(),
                })
            }
            OperandKind::Immediate(ImmediateOperand { width }) => {
                return Ok(FieldType::bits(width));
            }
            OperandKind::BoundedImmediate(BoundedImmediate { width, max }) => {
                return Ok(FieldType::bounded(width, max));
            }
            OperandKind::WidthSelector => {
                bail!("width selector has no IR type; should be filtered before type_for_operand")
            }
        };
        let name = ty.name().to_string();
        self.insert_type(ty)?;
        Ok(FieldType::Named(name))
    }

    fn insert_type(&mut self, ty: Type) -> Result<()> {
        if let Some(existing) = self.types.iter().find(|t| t.name() == ty.name()) {
            if existing != &ty {
                bail!("type `{}` defined with conflicting shape", ty.name());
            }
            return Ok(());
        }
        self.types.push(ty);
        Ok(())
    }
}

/// The types the operands imply for the encoding's fields.
fn segment_types(operands: &[Operand]) -> BTreeMap<&str, Primitive> {
    operands
        .iter()
        .filter_map(|operand| {
            let field = operand.field.as_deref()?;
            let OperandKind::BoundedImmediate(BoundedImmediate { width, max }) = &operand.kind
            else {
                return None;
            };
            Some((field, Primitive::bounded(*width, *max)))
        })
        .collect()
}

/// The instruction word's layout.
fn encoding_layout(
    field_settings: &FieldSettings,
    types: &BTreeMap<&str, Primitive>,
) -> Result<Encoding> {
    let segments = field_settings
        .fields
        .iter()
        .map(|field_setting| field_segment(field_setting, types))
        .collect::<Result<_>>()?;
    Ok(Encoding { segments })
}

/// The run of bits one encoding field occupies.
fn field_segment(
    field_setting: &FieldSetting,
    types: &BTreeMap<&str, Primitive>,
) -> Result<Segment> {
    let value = setting_pattern(&field_setting.setting).with_context(|| {
        format!(
            "field `{}`",
            field_setting.field.name.as_deref().unwrap_or("<unnamed>")
        )
    })?;
    Ok(Segment {
        lsb: field_setting
            .field
            .shift()
            .context("field position")?
            .try_into()?,
        name: field_setting.field.name.clone(),
        value,
        declared_ty: field_setting
            .field
            .name
            .as_deref()
            .and_then(|name| types.get(name))
            .cloned(),
    })
}

fn register_type(class: RegisterClass, index_bits: u8) -> Type {
    Type::Struct(StructType {
        name: match class {
            RegisterClass::Gpr => "Gpr".to_string(),
            RegisterClass::GprSp => "GprSp".to_string(),
        },
        fields: vec![Field {
            name: "index".to_string(),
            ty: FieldType::bits(index_bits),
        }],
    })
}

fn enum_type(inst_form_sect: &InstFormSect, variants: Vec<String>) -> Type {
    Type::Enum(EnumType {
        name: enum_type_name(inst_form_sect),
        variants,
    })
}

fn enum_type_name(inst_form_sect: &InstFormSect) -> String {
    let mut name = inst_form_sect.id.to_upper_camel_case();
    name.push_str("Op");
    name
}

fn ir_type_name(encoding: &mra::spec::Encoding) -> String {
    encoding.name.to_upper_camel_case()
}

fn field_name(variable: &str) -> String {
    variable
        .split('|')
        .next()
        .expect("non-empty split")
        .to_ascii_lowercase()
}
