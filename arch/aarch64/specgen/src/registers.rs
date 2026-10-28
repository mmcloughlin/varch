//! The register operands the specification declares.

use anyhow::{Result, bail};
use heck::ToSnakeCase;
use isaspec::{Field, FieldType, RegisterName, StructType, Type};
use strum::{EnumIter, IntoEnumIterator, IntoStaticStr};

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

    /// Every file of the class registers.
    fn files(self) -> Vec<RegisterFile> {
        match self {
            Self::Gpr => GprWidth::iter().map(RegisterFile::Gpr).collect(),
            Self::GprSp => GprWidth::iter().map(RegisterFile::GprSp).collect(),
        }
    }

    /// The file of the class registers at width `bits`.
    pub fn file_of_width(self, bits: u32) -> Result<RegisterFile> {
        for file in self.files() {
            if file.bits() == bits {
                return Ok(file);
            }
        }
        bail!("a `{}` register has no {bits}-bit view", self.type_name());
    }

    /// The file of the class registers for a width letter: `W` is `w0`.
    pub fn file_of_letter(self, letter: &str) -> Result<RegisterFile> {
        for file in self.files() {
            if file.letter() == letter {
                return Ok(file);
            }
        }
        bail!(
            "a `{}` register has no view written `{letter}`",
            self.type_name()
        );
    }
}

/// A general-purpose register's width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, IntoStaticStr)]
pub enum GprWidth {
    /// 32 bits, as `w0`.
    W,
    /// 64 bits, as `x0`.
    X,
}

impl GprWidth {
    /// The width in bits.
    fn bits(self) -> u32 {
        match self {
            Self::W => 32,
            Self::X => 64,
        }
    }
}

/// A register file: the registers of one class, written in one view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterFile {
    /// A general-purpose register, the zero register at 31.
    Gpr(GprWidth),
    /// A general-purpose register, the stack pointer at 31.
    GprSp(GprWidth),
}

impl RegisterFile {
    /// The class of the file's registers.
    pub fn class(self) -> RegisterClass {
        match self {
            Self::Gpr(_) => RegisterClass::Gpr,
            Self::GprSp(_) => RegisterClass::GprSp,
        }
    }

    /// The width in bits.
    fn bits(self) -> u32 {
        match self {
            Self::Gpr(width) | Self::GprSp(width) => width.bits(),
        }
    }

    /// The letter the manuals write the file's registers with, such as `W`.
    fn letter(self) -> &'static str {
        match self {
            Self::Gpr(width) | Self::GprSp(width) => width.into(),
        }
    }

    /// The file's name, such as `gpr_w`.
    pub fn name(self) -> String {
        format!(
            "{}_{}",
            self.class().type_name().to_snake_case(),
            self.letter().to_lowercase()
        )
    }

    /// The file as the syntax declares it.
    fn syntax(self) -> isaspec::RegisterFile {
        let prefix = self.letter().to_lowercase();
        let register_31 = RegisterName {
            index: 31,
            name: match self {
                Self::Gpr(_) => format!("{prefix}zr"),
                Self::GprSp(GprWidth::W) => "wsp".to_string(),
                Self::GprSp(GprWidth::X) => "sp".to_string(),
            },
        };
        isaspec::RegisterFile {
            name: self.name(),
            ty: self.class().type_name().to_string(),
            index: REGISTER_INDEX.to_string(),
            prefix,
            names: vec![register_31],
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

/// Every register file, class by class.
pub fn register_files() -> Vec<isaspec::RegisterFile> {
    let mut files = Vec::new();
    for class in RegisterClass::iter() {
        for file in class.files() {
            files.push(file.syntax());
        }
    }
    files
}
