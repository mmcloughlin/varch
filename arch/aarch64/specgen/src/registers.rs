//! The register operands the specification declares.

use heck::ToSnakeCase;
use isaspec::{Field, FieldType, NumberName, NumberSpelling, RegisterFile, StructType, Type};
use strum::{EnumIter, EnumString, IntoEnumIterator};

/// The name of the field holding a register type's index.
const REGISTER_INDEX: &str = "index";

/// A register operand's IR type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter)]
pub enum RegisterClass {
    /// General-purpose register, ZR-encoded at index 31.
    Gpr,
    /// General-purpose register, SP-encoded at index 31.
    GprSp,
}

impl RegisterClass {
    /// The name of the IR type a register of the class takes.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Gpr => "Gpr",
            Self::GprSp => "GprSp",
        }
    }
}

/// A general-purpose register's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString)]
pub enum RegisterWidth {
    /// 32 bits, as `w0`.
    W,
    /// 64 bits, as `x0`.
    X,
}

impl RegisterWidth {
    /// The letter a register of the width is written with.
    fn prefix(self) -> char {
        match self {
            Self::W => 'w',
            Self::X => 'x',
        }
    }

    /// The width in bits.
    pub fn bits(self) -> u32 {
        match self {
            Self::W => 32,
            Self::X => 64,
        }
    }
}

/// The IR type of a register of `class`.
pub fn register_type(class: RegisterClass, index_bits: u8) -> Type {
    Type::Struct(StructType {
        name: class.type_name().to_string(),
        fields: vec![Field {
            name: REGISTER_INDEX.to_string(),
            ty: FieldType::bits(index_bits),
        }],
    })
}

/// The name of the register file of `class` and `width`.
pub fn register_file_name(class: RegisterClass, width: RegisterWidth) -> String {
    format!("{}_{}", class.type_name().to_snake_case(), width.prefix())
}

/// The register files of every class and width.
pub fn register_files() -> Vec<RegisterFile> {
    let mut files = Vec::new();
    for class in RegisterClass::iter() {
        for width in RegisterWidth::iter() {
            files.push(register_file(class, width));
        }
    }
    files
}

/// The register file of a register of `class` and `width`.
///
/// Index 31 is named: as the stack pointer where the class may be it, and
/// as the zero register otherwise.
fn register_file(class: RegisterClass, width: RegisterWidth) -> RegisterFile {
    let prefix = width.prefix();
    let register_31 = NumberName {
        number: 31,
        name: match (class, width) {
            (RegisterClass::Gpr, _) => format!("{prefix}zr"),
            (RegisterClass::GprSp, RegisterWidth::W) => "wsp".to_string(),
            (RegisterClass::GprSp, RegisterWidth::X) => "sp".to_string(),
        },
    };
    RegisterFile {
        name: register_file_name(class, width),
        ty: class.type_name().to_string(),
        index: REGISTER_INDEX.to_string(),
        spelling: NumberSpelling {
            prefix: prefix.to_string(),
            names: vec![register_31],
        },
    }
}
