use anyhow::{Context, Result, bail};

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
}

/// One table, its columns named by its header row.
#[derive(Debug, Clone)]
pub struct Table {
    number: u32,
    caption: String,
    columns: Vec<String>,
    /// Body cells row by row, each row filling every column.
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

    /// Column headings, in order.
    pub fn columns(&self) -> &[String] {
        &self.columns
    }

    /// Body rows, in order.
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

/// Text of a cell, cross-references rendered as the section they name.
///
/// The published XML indents the markup inside a cell, so runs of whitespace
/// collapse to a single space and the result is trimmed.
fn cell_text(td: &schema::Td) -> Result<String> {
    let Some(t) = &td.t else {
        return Ok(String::new());
    };
    let parts: Vec<&str> = t.content.iter().map(content_text).collect::<Result<_>>()?;
    Ok(parts
        .concat()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "))
}

/// Text of one inline piece of a cell's content.
///
/// A cross-reference carries its rendered text in an attribute and has no
/// element content, so reading element text alone would drop it.
fn content_text(content: &schema::TContent) -> Result<&str> {
    Ok(match content {
        schema::TContent::CharData(text) => text.as_str(),
        schema::TContent::Xref(xref) => &xref.derived_content,
        schema::TContent::Tt(tt) => &tt.char_data,
        schema::TContent::Em(em) => &em.char_data,
        schema::TContent::Strong(strong) => &strong.char_data,
        schema::TContent::Bcp14(bcp14) => &bcp14.char_data,
        // An external reference and a contact hold no text to render, so
        // rendering the cell would silently lose them.
        schema::TContent::Eref(eref) => bail!("cell links to {}", eref.target),
        schema::TContent::Contact(contact) => bail!("cell names {}", contact.fullname),
    })
}
