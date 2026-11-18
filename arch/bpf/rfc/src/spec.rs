use std::str::FromStr;

use anyhow::{Context, Result, bail};
use bpf_notation::Expr;

use crate::schema;

/// Prefix the published XML gives every table identifier.
const TABLE_ID_PREFIX: &str = "table-";

/// The BPF RFC Document.
///
/// Provides access to the structured tables within the document.
#[derive(Debug, Clone)]
pub struct Document {
    tables: Vec<Table>,
}

impl Document {
    /// Extract structured data from the BPF RFC document.
    pub fn from_xml(rfc: &schema::Rfc) -> Result<Self> {
        let mut tables = Vec::new();
        for section in rfc.middle.section.iter().chain(&rfc.back.section) {
            tables.extend(tables_in_section(section)?);
        }
        Ok(Self { tables })
    }

    /// The table with the given caption.
    pub fn table(&self, caption: &str) -> Result<&Table> {
        self.tables
            .iter()
            .find(|table| table.caption == caption)
            .with_context(|| format!("document has no table captioned {caption:?}"))
    }

    /// Every table in document order.
    pub fn tables(&self) -> &[Table] {
        &self.tables
    }

    /// Every converted row of the captioned table.
    fn rows<T>(&self, caption: &str) -> Result<Vec<T>>
    where
        T: for<'a> TryFrom<Row<'a>, Error = anyhow::Error>,
    {
        self.table(caption)?
            .rows()
            .enumerate()
            .map(|(index, row)| {
                T::try_from(row).with_context(|| format!("table {caption:?} row {index}"))
            })
            .collect()
    }
}

/// One table of the document.
///
/// The header row names its columns.
#[derive(Debug, Clone)]
pub struct Table {
    number: u32,
    caption: String,
    columns: Vec<String>,
    /// Body cells in row-major order.
    cells: Vec<String>,
}

impl Table {
    /// Number the document cites this table by.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// Caption the document gives this table.
    pub fn caption(&self) -> &str {
        &self.caption
    }

    /// Column headings as the header row gives them.
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// Body rows in document order.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_>> {
        self.cells
            .chunks_exact(self.columns.len())
            .map(|cells| Row {
                columns: &self.columns,
                cells,
            })
    }
}

impl TryFrom<&schema::Table> for Table {
    type Error = anyhow::Error;

    fn try_from(table: &schema::Table) -> Result<Self> {
        let caption = table.name.char_data.clone();

        // Read the number the document cites the table by.
        let number = table
            .pn
            .strip_prefix(TABLE_ID_PREFIX)
            .and_then(|number| number.parse().ok())
            .with_context(|| format!("unexpected table id: {}", table.pn))?;

        // Name the columns from the header row.
        let columns: Vec<String> = table
            .thead
            .tr
            .th
            .iter()
            .map(|th| th.char_data.clone())
            .collect();
        if columns.is_empty() {
            bail!("table {caption:?} has no header row");
        }

        // Read the body, every row filling the header's columns.
        let mut cells = Vec::with_capacity(table.tbody.tr.len() * columns.len());
        for (index, tr) in table.tbody.tr.iter().enumerate() {
            if tr.td.len() != columns.len() {
                bail!(
                    "table {caption:?} row {index} has {} cells under {} columns",
                    tr.td.len(),
                    columns.len()
                );
            }
            for td in &tr.td {
                cells.push(cell_text(td)?);
            }
        }

        Ok(Self {
            number,
            caption,
            columns,
            cells,
        })
    }
}

/// One body row of a table.
#[derive(Debug, Clone, Copy)]
pub struct Row<'a> {
    columns: &'a [String],
    cells: &'a [String],
}

impl Row<'_> {
    /// The cell under the named column.
    pub fn cell(&self, column: &str) -> Result<&str> {
        let index = self
            .columns
            .iter()
            .position(|heading| heading == column)
            .with_context(|| format!("no column {column:?} in {:?}", self.columns))?;
        Ok(&self.cells[index])
    }

    /// An owned copy of the cell under the named column.
    pub fn text(&self, column: &str) -> Result<String> {
        Ok(self.cell(column)?.to_string())
    }

    /// The hexadecimal byte under the named column.
    pub fn hex_byte(&self, column: &str) -> Result<u8> {
        let cell = self.cell(column)?;
        let digits = cell
            .strip_prefix("0x")
            .with_context(|| format!("{column}: not hexadecimal: {cell}"))?;
        u8::from_str_radix(digits, 16).with_context(|| format!("{column}: not a byte: {cell}"))
    }

    /// The parsed value under the named column.
    pub fn parse<T>(&self, column: &str) -> Result<T>
    where
        T: FromStr,
        T::Err: Into<anyhow::Error>,
    {
        let cell = self.cell(column)?;
        cell.parse::<T>()
            .map_err(Into::into)
            .with_context(|| format!("{column}: unrecognized value: {cell}"))
    }

    /// The slash-separated values under the named column.
    pub fn slash_list(&self, column: &str) -> Result<Vec<u32>> {
        let cell = self.cell(column)?;
        cell.split('/')
            .map(|value| {
                value
                    .parse()
                    .with_context(|| format!("{column}: not a number: {value}"))
            })
            .collect()
    }

    /// The comma-separated names under the named column.
    pub fn comma_list(&self, column: &str) -> Result<Vec<String>> {
        Ok(self
            .cell(column)?
            .split(',')
            .map(|name| name.trim().to_string())
            .collect())
    }
}

/// Constraint a table row places on an instruction field.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// The row constrains no value.
    Any,
    /// The row pins the field to this value.
    Fixed(u32),
}

impl FromStr for Constraint {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        if s == "any" {
            return Ok(Self::Any);
        }
        let (digits, radix) = match s.strip_prefix("0x") {
            Some(digits) => (digits, 16),
            None => (s, 10),
        };
        Ok(Self::Fixed(u32::from_str_radix(digits, radix)?))
    }
}

/// Tables in a section and everything nested in it.
fn tables_in_section(section: &schema::Section) -> Result<Vec<Table>> {
    let mut tables = Vec::new();
    for content in &section.content {
        match content {
            schema::SectionContent::Table(table) => tables.push(table.as_ref().try_into()?),
            schema::SectionContent::Section(sub) => tables.extend(tables_in_section(sub)?),
            schema::SectionContent::Dl(dl) => tables.extend(tables_in_definitions(dl)?),
            // No other content of this document holds a table.
            schema::SectionContent::Name(_)
            | schema::SectionContent::T(_)
            | schema::SectionContent::Ul(_)
            | schema::SectionContent::Aside(_)
            | schema::SectionContent::Artwork(_)
            | schema::SectionContent::Author(_) => {}
        }
    }
    Ok(tables)
}

/// Tables nested in a definition list.
///
/// The document places three of its tables inside a definition entry
/// rather than directly under a section.
fn tables_in_definitions(dl: &schema::Dl) -> Result<Vec<Table>> {
    let mut tables = Vec::new();
    for content in &dl.content {
        let dd = match content {
            schema::DlContent::Dd(dd) => dd,
            schema::DlContent::Dt(_) => continue,
        };
        for content in &dd.content {
            match content {
                schema::DdContent::Table(table) => tables.push(table.as_ref().try_into()?),
                schema::DdContent::Dl(sub) => tables.extend(tables_in_definitions(sub)?),
                // No other content of this document holds a table.
                schema::DdContent::T(_)
                | schema::DdContent::Ol(_)
                | schema::DdContent::Xref(_)
                | schema::DdContent::Artwork(_)
                | schema::DdContent::CharData(_) => {}
            }
        }
    }
    Ok(tables)
}

/// Text of a cell.
fn cell_text(td: &schema::Td) -> Result<String> {
    let Some(t) = &td.t else {
        return Ok(String::new());
    };
    let parts: Vec<&str> = t.content.iter().map(content_text).collect::<Result<_>>()?;
    // Collapse redundant whitespace present in the published XML.
    Ok(parts
        .concat()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "))
}

/// Text of one inline piece of a cell's content.
fn content_text(content: &schema::TContent) -> Result<&str> {
    Ok(match content {
        schema::TContent::CharData(text) => text.as_str(),
        // A cross-reference has no element content. Its `derivedContent`
        // attribute holds the readable form, such as `Section 5`.
        schema::TContent::Xref(xref) => &xref.derived_content,
        schema::TContent::Tt(tt) => tt.as_str(),
        schema::TContent::Em(em) => em.as_str(),
        schema::TContent::Strong(strong) => strong.as_str(),
        schema::TContent::Bcp14(bcp14) => bcp14.as_str(),
        // An external reference and a contact hold no text to render, so
        // rendering the cell would silently lose them.
        schema::TContent::Eref(eref) => bail!("cell links to {}", eref.target),
        schema::TContent::Contact(contact) => bail!("cell names {}", contact.fullname),
    })
}

/// Declare the document's tables.
///
/// Each declaration maps one table of the RFC onto a Rust type. Captions and
/// column headings are quoted as the document writes them.
macro_rules! tables {
    (
        $(
            $caption:literal {
                $(#[$row_doc:meta])*
                struct $row:ident {
                    $(
                        $(#[$column_doc:meta])*
                        $field:ident: $ty:ty = $reader:ident($column:literal)
                    ),* $(,)?
                }

                $(#[$accessor_doc:meta])*
                fn $accessor:ident;
            }
        )*
    ) => {
        $(
            $(#[$row_doc])*
            #[derive(Debug, Clone)]
            pub struct $row {
                $(
                    $(#[$column_doc])*
                    pub $field: $ty,
                )*
            }

            impl TryFrom<Row<'_>> for $row {
                type Error = anyhow::Error;

                fn try_from(row: Row<'_>) -> Result<Self> {
                    Ok(Self {
                        $($field: row.$reader($column)?,)*
                    })
                }
            }
        )*

        impl Document {
            $(
                $(#[$accessor_doc])*
                pub fn $accessor(&self) -> Result<Vec<$row>> {
                    self.rows($caption)
                }
            )*
        }
    };
}

tables! {
    "Instruction Class" {
        /// One row of the instruction class table.
        struct Class {
            name: String = text("class"),
            value: u8 = hex_byte("Value"),
            description: String = text("Description"),
        }

        /// The classes the opcode's low three bits select.
        fn classes;
    }

    "Source Operand Location" {
        /// One row of the source operand location table.
        struct Source {
            name: String = text("source"),
            /// Value of the opcode's source bit.
            ///
            /// This table writes it in decimal where the class table writes
            /// hexadecimal.
            value: u8 = parse("Value"),
            description: String = text("Description"),
        }

        /// The operand locations the opcode's source bit selects.
        fn sources;
    }

    "Arithmetic Instructions" {
        /// One row of the arithmetic instruction table.
        struct ArithmeticOp {
            name: String = text("Name"),
            code: u8 = hex_byte("code"),
            /// Offsets selecting this operation.
            ///
            /// The table lists several where one code covers a family of
            /// widths.
            offsets: Vec<u32> = slash_list("offset"),
            description: String = text("Description"),
        }

        /// The arithmetic operations of the ALU and ALU64 classes.
        fn arithmetic;
    }

    "Byte Swap Instructions" {
        /// One row of the byte swap instruction table.
        struct ByteSwap {
            class: String = text("class"),
            /// The byte order the source bit selects, or `Reserved` where the
            /// class leaves the bit unused.
            source: String = text("source"),
            value: u8 = parse("Value"),
            description: String = text("Description"),
        }

        /// What the source bit selects in each class's END operation.
        fn byte_swaps;
    }

    "Jump Instructions" {
        /// One row of the jump instruction table.
        ///
        /// The table heads its mnemonic column `code` and its numeric column
        /// `Value`. The fields below take them the other way round.
        struct JumpOp {
            name: String = text("code"),
            code: u8 = hex_byte("Value"),
            src_reg: Constraint = parse("src_reg"),
            description: String = text("Description"),
            notes: String = text("Notes"),
        }

        /// The jump operations of the JMP and JMP32 classes.
        fn jumps;
    }

    "Mode Modifier" {
        /// One row of the mode modifier table.
        struct Mode {
            name: String = text("mode"),
            value: u8 = parse("Value"),
            description: String = text("Description"),
        }

        /// The modes of the LD, LDX, ST and STX classes.
        fn modes;
    }

    "Size Modifier" {
        /// One row of the size modifier table.
        struct Size {
            name: String = text("size"),
            value: u8 = parse("Value"),
            description: String = text("Description"),
        }

        /// The access sizes of the LD, LDX, ST and STX classes.
        fn sizes;
    }

    "Simple Atomic Operations" {
        /// One row of the simple atomic operations table.
        struct SimpleAtomicOp {
            name: String = text("imm"),
            value: u8 = hex_byte("Value"),
            description: String = text("Description"),
        }

        /// The simple operations of the ATOMIC mode, which the immediate selects.
        fn simple_atomics;
    }

    "Complex Atomic Operations and a Modifier" {
        /// One row of the complex atomic operations table.
        struct ComplexAtomicOp {
            name: String = text("imm"),
            /// The immediate, as an expression in the RFC's notation.
            ///
            /// Complex operations refer to the modifier's row: `0xe0 | FETCH`.
            value: Expr = parse("Value"),
            description: String = text("Description"),
        }

        /// The complex operations of the ATOMIC mode, and the modifier.
        fn complex_atomics;
    }

    "Initial BPF Instruction Set Values" {
        /// One row of the appendix table of initial instruction set values.
        ///
        /// The IANA registry was seeded from this table and is the live list;
        /// this is the set as the RFC published it.
        struct InitialInstruction {
            opcode: u8 = hex_byte("opcode"),
            src_reg: Constraint = parse("src_reg"),
            /// The header breaks this column's name across a hyphen.
            offset: Constraint = parse("off-set"),
            imm: Constraint = parse("imm"),
            description: String = text("Description"),
            groups: Vec<String> = comma_list("Groups"),
            reference: String = text("Ref"),
        }

        /// The instruction set as the RFC published it.
        fn initial_instructions;
    }
}
