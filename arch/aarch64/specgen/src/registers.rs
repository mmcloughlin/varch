//! The register operands the specification declares.

use std::str::FromStr;

use anyhow::{Context, Result, bail};
use heck::ToSnakeCase;
use isaspec::{Field, FieldType, RegisterName, StructType, Type};
use strum::{EnumIter, EnumString, IntoEnumIterator, IntoStaticStr};

/// The name of the field holding a register type's index.
const REGISTER_INDEX: &str = "index";

/// A register operand's IR type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter)]
pub enum RegisterClass {
    /// General-purpose register, ZR-encoded at index 31.
    Gpr,
    /// General-purpose register, SP-encoded at index 31.
    GprSp,
    /// SIMD&FP register.
    SimdFp,
}

impl RegisterClass {
    /// The name of the IR type a register of the class takes.
    pub fn type_name(self) -> &'static str {
        match self {
            Self::Gpr => "Gpr",
            Self::GprSp => "GprSp",
            Self::SimdFp => "SimdFp",
        }
    }

    /// Every file of the class registers.
    fn files(self) -> Vec<RegisterFile> {
        match self {
            Self::Gpr => GprWidth::iter().map(RegisterFile::Gpr).collect(),
            Self::GprSp => GprWidth::iter().map(RegisterFile::GprSp).collect(),
            Self::SimdFp => SimdFpView::iter().map(RegisterFile::SimdFp).collect(),
        }
    }

    /// The file of the class registers at width `bits`.
    pub fn file_of_width(self, bits: u32) -> Result<RegisterFile> {
        for file in self.files() {
            if file.bits() == Some(bits) {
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
    /// 32 bits, written `w0`.
    W,
    /// 64 bits, written `x0`.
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

/// A SIMD&FP register's view.
#[derive(Debug, Clone, Copy, PartialEq, Eq, EnumIter, EnumString, IntoStaticStr)]
pub enum SimdFpView {
    /// 8 bits, written `b0`.
    B,
    /// 16 bits, written `h0`.
    H,
    /// 32 bits, written `s0`.
    S,
    /// 64 bits, written `d0`.
    D,
    /// 128 bits, written `q0`.
    Q,
    /// The whole register, written `v0`, its width given by an arrangement.
    V,
}

impl SimdFpView {
    /// The width in bits.
    ///
    /// `None` when not stated by the view, for example for the whole register.
    fn bits(self) -> Option<u32> {
        match self {
            Self::B => Some(8),
            Self::H => Some(16),
            Self::S => Some(32),
            Self::D => Some(64),
            Self::Q => Some(128),
            Self::V => None,
        }
    }
}

/// The arrangement of a vector register: its number of lanes and their view.
///
/// For example, `8B` is eight byte lanes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arrangement {
    lanes: u32,
    element: SimdFpView,
}

impl Arrangement {
    /// Text representation of the arrangement suitable for an identifier.
    ///
    /// The letter first followed by the number of lanes. For example, `8B` is
    /// `B8`.
    pub fn ident(&self) -> String {
        let letter: &str = self.element.into();
        format!("{letter}{}", self.lanes)
    }
}

impl FromStr for Arrangement {
    type Err = anyhow::Error;

    fn from_str(text: &str) -> Result<Self> {
        // Split the lane count from the element's letter: `8` and `B`.
        let Some(split) = text.find(|c: char| !c.is_ascii_digit()) else {
            bail!("`{text}` names no element");
        };
        let (lanes, letter) = text.split_at(split);
        let lanes = lanes
            .parse()
            .with_context(|| format!("`{text}` has no lane count"))?;
        let element: SimdFpView = letter
            .parse()
            .with_context(|| format!("`{letter}` is no SIMD&FP view"))?;

        // The whole register is no lane.
        if element == SimdFpView::V {
            bail!("`{text}` arranges whole registers");
        }
        Ok(Self { lanes, element })
    }
}

/// A register file: the registers of one class, written in one view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegisterFile {
    /// A general-purpose register, the zero register at 31.
    Gpr(GprWidth),
    /// A general-purpose register, the stack pointer at 31.
    GprSp(GprWidth),
    /// A SIMD&FP register.
    SimdFp(SimdFpView),
}

impl RegisterFile {
    /// The class of the file's registers.
    pub fn class(self) -> RegisterClass {
        match self {
            Self::Gpr(_) => RegisterClass::Gpr,
            Self::GprSp(_) => RegisterClass::GprSp,
            Self::SimdFp(_) => RegisterClass::SimdFp,
        }
    }

    /// The width in bits.
    ///
    /// `None` when not stated by the file, for example for the whole SIMD&FP
    /// register.
    fn bits(self) -> Option<u32> {
        match self {
            Self::Gpr(width) | Self::GprSp(width) => Some(width.bits()),
            Self::SimdFp(view) => view.bits(),
        }
    }

    /// The letter the manuals write the file's registers with, such as `W`.
    fn letter(self) -> &'static str {
        match self {
            Self::Gpr(width) | Self::GprSp(width) => width.into(),
            Self::SimdFp(view) => view.into(),
        }
    }

    /// The prefix the file's registers are written with, such as `w`.
    fn prefix(self) -> String {
        self.letter().to_lowercase()
    }

    /// The registers the file writes by name rather than by number: the zero
    /// register or the stack pointer at 31.
    fn register_names(self) -> Vec<RegisterName> {
        let name = match self {
            Self::Gpr(_) => format!("{}zr", self.prefix()),
            Self::GprSp(GprWidth::W) => "wsp".to_string(),
            Self::GprSp(GprWidth::X) => "sp".to_string(),
            Self::SimdFp(_) => return Vec::new(),
        };
        vec![RegisterName { index: 31, name }]
    }

    /// The file's name, such as `gpr_w`.
    pub fn name(self) -> String {
        format!(
            "{}_{}",
            self.class().type_name().to_snake_case(),
            self.prefix()
        )
    }

    /// The file as the syntax declares it.
    fn syntax(self) -> isaspec::RegisterFile {
        isaspec::RegisterFile {
            name: self.name(),
            ty: self.class().type_name().to_string(),
            index: REGISTER_INDEX.to_string(),
            prefix: self.prefix(),
            names: self.register_names(),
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
