//! Assembles the ISA specification from classified encodings.

use std::collections::BTreeSet;

use anyhow::{Context, Result, bail};
use heck::ToUpperCamelCase;
use isaspec::{
    Encoding, Entry, EnumType, Field, FieldType, Module, Specification, StructType, Syntax, Type,
    WordWidth,
};
use mra::spec::Spec;

use crate::classify::{
    Classification, EnumOperand, EnumVariant, ImmediateOperand, Operand, OperandKind, Operands,
    RegisterOperand, SplitImmediate, part_name, segment,
};
use crate::decode_tree::build_decode_tree;
use crate::mapping::Mappings;
use crate::registers::{register_files, register_type};

/// AArch64 instructions are uniformly 32 bits.
const WORD_WIDTH: WordWidth = WordWidth::new(32).expect("32 is a valid word width");

/// Builds an [`isaspec::Specification`] from MRA data.
#[derive(Debug)]
pub struct Generator<'a> {
    spec: &'a Spec,
    types: Vec<Type>,
    entries: Vec<Entry>,
    mappings: Mappings,
    templates: Vec<isaspec::Template>,
}

impl<'a> Generator<'a> {
    pub fn new(spec: &'a Spec) -> Self {
        Self {
            spec,
            types: Vec::new(),
            entries: Vec::new(),
            mappings: Mappings::new(),
            templates: Vec::new(),
        }
    }

    /// Add a classified encoding to the specification.
    pub fn add(&mut self, classification: &Classification) -> Result<()> {
        let name = &classification.name;
        let layout = classification.layout();
        let ir = self
            .compose_ir(name, &classification.operands, &layout)
            .with_context(|| format!("compose encoding `{name}`"))?;
        let entry = Entry {
            name: name.clone(),
            encoding: layout,
            ir,
        };
        self.mappings
            .add_encoding(&entry, classification)
            .with_context(|| format!("map encoding `{name}`"))?;
        self.entries.push(entry);
        self.templates.push(isaspec::Template {
            name: name.clone(),
            terms: classification.terms.clone(),
        });
        Ok(())
    }

    /// The derived specification of the added encodings.
    pub fn build(self) -> Result<Specification> {
        let encoding_names: Vec<&str> = self.entries.iter().map(|e| e.name.as_str()).collect();
        let decode_tree = build_decode_tree(self.spec, &encoding_names)?;
        let module = Module {
            word_width: WORD_WIDTH,
            types: self.types,
            entries: self.entries,
            decode_tree,
        };
        let mappings = self.mappings.build()?;
        let syntax = build_syntax(self.templates);
        Ok(Specification {
            module,
            mappings,
            syntax: Some(syntax),
        })
    }

    fn compose_ir(
        &mut self,
        name: &str,
        operands: &Operands,
        layout: &Encoding,
    ) -> Result<StructType> {
        let fields = operands
            .iter()
            .map(|operand| self.compose_field(operand, layout))
            .collect::<Result<_>>()?;
        Ok(StructType {
            name: ir_type_name(name),
            fields,
        })
    }

    fn compose_field(&mut self, operand: &Operand, layout: &Encoding) -> Result<Field> {
        Ok(Field {
            name: operand.ir_name(),
            ty: self.type_for_operand(operand, layout)?,
        })
    }

    fn type_for_operand(&mut self, operand: &Operand, layout: &Encoding) -> Result<FieldType> {
        let ty = match &operand.kind {
            OperandKind::Register(RegisterOperand {
                class,
                field,
                form: _,
            }) => register_type(*class, segment(layout, field)?.value.width()),
            OperandKind::Enum(EnumOperand {
                type_name,
                variants,
                field: _,
            }) => enum_type(type_name, variants),
            OperandKind::SplitImmediate(SplitImmediate { type_name, fields }) => {
                Type::Struct(StructType {
                    name: type_name.clone(),
                    fields: fields
                        .iter()
                        .map(|field| split_part(layout, field))
                        .collect::<Result<_>>()?,
                })
            }
            // An immediate takes the values the architecture states for it.
            OperandKind::Immediate(ImmediateOperand { values, .. }) => {
                return Ok(FieldType::Primitive(values.clone()));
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

/// The syntax of the templates.
fn build_syntax(templates: Vec<isaspec::Template>) -> Syntax {
    let used: BTreeSet<&str> = templates
        .iter()
        .flat_map(isaspec::Template::register_file_names)
        .collect();
    let register_files = register_files()
        .into_iter()
        .filter(|file| used.contains(file.name.as_str()))
        .collect();
    Syntax {
        register_files,
        templates,
    }
}

/// One part of a split immediate's struct.
fn split_part(layout: &Encoding, field: &str) -> Result<Field> {
    Ok(Field {
        name: part_name(field),
        ty: FieldType::bits(segment(layout, field)?.value.width()),
    })
}

fn enum_type(name: &str, variants: &[EnumVariant]) -> Type {
    Type::Enum(EnumType {
        name: name.to_string(),
        variants: variants.iter().map(|v| v.ident.clone()).collect(),
    })
}

fn ir_type_name(name: &str) -> String {
    name.to_upper_camel_case()
}
