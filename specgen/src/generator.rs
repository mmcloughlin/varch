//! Generator that composes isaspec entries from MRA spec data.

use anyhow::{Context, Result, bail};
use heck::ToUpperCamelCase;
use isaspec::{BitPattern, Entry, EnumType, Field, FieldType, Module, StructType, Type};
use mra::spec::{
    Bit, BitSetting, Explanation, FieldSettings, InstClass, InstFormSect, Mask, Notation, Pattern,
    Placeholder, Setting, Spec,
};

use crate::operand::{
    EnumOperand, ImmediateOperand, Operand, RegisterClass, RegisterOperand, SplitImmediate,
    classify_operand,
};

/// Builds an [`isaspec::Module`] by composing entries from MRA data.
pub struct Generator<'a> {
    spec: &'a Spec,
    types: Vec<Type>,
    entries: Vec<Entry>,
}

struct EncodingRef<'a> {
    inst_form_sect: &'a InstFormSect,
    inst_class: &'a InstClass,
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
            &target.inst_class.reg_diagram.field_settings,
            &target.encoding.field_settings,
        )
        .with_context(|| {
            format!(
                "merge encoding `{}` in iclass `{}`",
                target.encoding.name, target.inst_class.id
            )
        })?;
        let encoding_layout = compose_encoding(&field_settings)?;
        let explanations = target
            .inst_form_sect
            .explanations_for(&target.encoding.name);
        let ir = self.compose_ir(
            target.inst_form_sect,
            target.encoding,
            &explanations,
            &field_settings,
        )?;
        self.entries.push(Entry {
            name: target.encoding.name.clone(),
            encoding: encoding_layout,
            ir,
        });
        Ok(())
    }

    /// Consume the generator and return the assembled module.
    pub fn build(self) -> Module {
        Module {
            types: self.types,
            entries: self.entries,
        }
    }

    fn find_encoding(&self, name: &str) -> Result<EncodingRef<'a>> {
        let mut found = None;
        for ifs in &self.spec.inst_form_sects {
            for iclass in &ifs.classes.inst_classes {
                for encoding in &iclass.encodings {
                    if encoding.name == name {
                        if found.is_some() {
                            bail!("encoding `{name}` matched more than once");
                        }
                        found = Some(EncodingRef {
                            inst_form_sect: ifs,
                            inst_class: iclass,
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
        inst_form_sect: &InstFormSect,
        encoding: &mra::spec::Encoding,
        explanations: &[&Explanation],
        field_settings: &FieldSettings,
    ) -> Result<StructType> {
        let fields = encoding
            .asmtemplate
            .placeholders()
            .map(|p| self.compose_field(p, inst_form_sect, explanations, field_settings))
            .filter_map(Result::transpose)
            .collect::<Result<_>>()?;
        Ok(StructType {
            name: ir_type_name(encoding),
            fields,
        })
    }

    fn compose_field(
        &mut self,
        placeholder: &Placeholder,
        inst_form_sect: &InstFormSect,
        explanations: &[&Explanation],
        field_settings: &FieldSettings,
    ) -> Result<Option<Field>> {
        let Notation::Variable(variable) = &placeholder.notation else {
            bail!("unexpected placeholder: {}", placeholder.notation);
        };
        let mut matches = explanations.iter().filter(|e| e.link == placeholder.link);
        let explanation = matches
            .next()
            .with_context(|| format!("no explanation for placeholder `{}`", placeholder.link))?;
        if matches.next().is_some() {
            bail!(
                "multiple explanations for placeholder `{}`",
                placeholder.link
            );
        }
        let operand = classify_operand(placeholder, explanation, field_settings)?;
        match operand {
            Operand::WidthSelector => Ok(None),
            operand => Ok(Some(Field {
                name: field_name(variable),
                ty: self.type_for_operand(operand, inst_form_sect)?,
            })),
        }
    }

    fn type_for_operand(
        &mut self,
        operand: Operand,
        inst_form_sect: &InstFormSect,
    ) -> Result<FieldType> {
        let ty = match operand {
            Operand::Register(RegisterOperand { class, index_bits }) => {
                register_type(class, index_bits)
            }
            Operand::Enum(EnumOperand { variants }) => enum_type(inst_form_sect, variants),
            Operand::SplitImmediate(SplitImmediate { name, fields }) => Type::Struct(StructType {
                name,
                fields: fields
                    .into_iter()
                    .map(|field| Field {
                        name: field.name,
                        ty: FieldType::bits(field.width),
                    })
                    .collect(),
            }),
            Operand::Immediate(ImmediateOperand { width }) => return Ok(FieldType::bits(width)),
            Operand::WidthSelector => {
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

fn compose_encoding(field_settings: &FieldSettings) -> Result<isaspec::Encoding> {
    let segments = field_settings
        .fields
        .iter()
        .map(|fs| {
            let mask = setting_mask(&fs.setting).with_context(|| {
                format!(
                    "field `{}`",
                    fs.field.name.as_deref().unwrap_or("<unnamed>")
                )
            })?;
            let value = bit_pattern(&mask)?;
            Ok(isaspec::Segment {
                lsb: fs.field.shift().context("field position")?.try_into()?,
                name: fs.field.name.clone(),
                value,
            })
        })
        .collect::<Result<_>>()?;
    Ok(isaspec::Encoding { segments })
}

/// Convert an MRA bit [`Mask`] into an isaspec [`BitPattern`].
fn bit_pattern(mask: &Mask) -> Result<BitPattern> {
    BitPattern::from_bits(
        mask.bits
            .iter()
            .map(|bit| match bit {
                Bit::Zero => isaspec::Bit::Zero,
                Bit::One => isaspec::Bit::One,
                Bit::Any => isaspec::Bit::Any,
            })
            .collect(),
    )
}

/// Project a [`Setting`] to a [`Mask`].
///
/// Bails on bit settings the layout does not yet model: should-be
/// bits, negated cell-level constraints, per-bit Z/N markers, and
/// unrefined placeholders that survived the merge (which typically
/// indicates a missing encoding overlay).
fn setting_mask(setting: &Setting) -> Result<Mask> {
    match setting {
        Setting::Bits { bits } => {
            let bits: Vec<Bit> = bits
                .iter()
                .map(|b| match b {
                    BitSetting::Zero => Ok(Bit::Zero),
                    BitSetting::One => Ok(Bit::One),
                    BitSetting::Empty => Ok(Bit::Any),
                    BitSetting::Placeholder => bail!("unrefined placeholder bit"),
                    BitSetting::ShouldBeZero | BitSetting::ShouldBeOne => {
                        bail!("should-be bits not yet supported")
                    }
                    BitSetting::NotZero | BitSetting::NotOne => {
                        bail!("negated bits not yet supported")
                    }
                })
                .collect::<Result<_>>()?;
            Ok(Mask { bits })
        }
        Setting::Variable { width, pattern } => match pattern {
            Pattern::Mask(m) => Ok(m.clone()),
            Pattern::Not(_) => bail!("!= constraints not yet supported"),
            Pattern::Any => Ok(Mask::any(*width)),
        },
    }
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
