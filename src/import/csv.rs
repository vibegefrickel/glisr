//! The parse of a lighterpack CSV text: the columns, the units and the list name.

use std::path::Path;

use anyhow::{Context, Result, bail};

use crate::model::{Grams, ImportRow};

const GRAMS_PER_OUNCE: f64 = 28.349_523_125;
const GRAMS_PER_POUND: f64 = 453.592_37;
const GRAMS_PER_KILOGRAM: f64 = 1000.0;

/// The positions of the columns in the header. Optional columns stay `None`.
struct Columns {
    name: usize,
    category: usize,
    description: Option<usize>,
    qty: Option<usize>,
    weight: usize,
    unit: Option<usize>,
    worn: Option<usize>,
    consumable: Option<usize>,
}

impl Columns {
    /// Reads the header. The names ignore the case. A missing required column is an error.
    fn of(headers: &::csv::StringRecord) -> Result<Self> {
        let find = |name: &str| {
            headers
                .iter()
                .position(|header| header.eq_ignore_ascii_case(name))
        };
        let required =
            |name: &str| find(name).with_context(|| format!("the CSV has no `{name}` column"));
        Ok(Self {
            name: required("Item Name")?,
            category: required("Category")?,
            description: find("desc"),
            qty: find("qty"),
            weight: required("weight")?,
            unit: find("unit"),
            worn: find("worn"),
            consumable: find("consumable"),
        })
    }
}

/// Reads the rows of the CSV text in file order and drops a BOM at the start.
pub(crate) fn parse(text: &str) -> Result<Vec<ImportRow>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    // The reader ends a CRLF record at the `\r` and counts its `\n` in the next record, so the
    // line of each record would be one too low.
    let text = text.replace("\r\n", "\n");
    let mut reader = ::csv::ReaderBuilder::new()
        .trim(::csv::Trim::All)
        .from_reader(text.as_bytes());
    let headers = reader.headers().context("read the CSV header")?.clone();
    let columns = Columns::of(&headers)?;
    let mut rows = Vec::new();
    for (index, record) in reader.records().enumerate() {
        let record = record.with_context(|| format!("read record {} of the CSV", index + 1))?;
        // A quoted field with a line break makes the record longer than one line, so the
        // position of the reader gives the line, not the count of the records.
        let line = record.position().map_or(0, ::csv::Position::line);
        rows.push(read_row(&columns, &record).with_context(|| format!("line {line} of the CSV"))?);
    }
    Ok(rows)
}

/// Turns one record into a row. An empty `qty` means 1, the word of a flag column sets the flag.
fn read_row(columns: &Columns, record: &::csv::StringRecord) -> Result<ImportRow> {
    let field = |index: Option<usize>| {
        index
            .and_then(|index| record.get(index))
            .unwrap_or_default()
    };
    let qty = match field(columns.qty) {
        "" => 1,
        text => text
            .parse()
            .with_context(|| format!("`{text}` is not a quantity"))?,
    };
    Ok(ImportRow {
        name: field(Some(columns.name)).to_owned(),
        category: field(Some(columns.category)).to_owned(),
        description: field(columns.description).to_owned(),
        qty,
        weight: to_grams(field(Some(columns.weight)), field(columns.unit))?,
        worn: flag(field(columns.worn), "Worn")?,
        consumable: flag(field(columns.consumable), "Consumable")?,
    })
}

/// Reads a flag column. lighterpack writes its word or nothing, and other text such as `FALSE`
/// is an error, so no row gets a flag by accident.
fn flag(text: &str, word: &str) -> Result<bool> {
    match text {
        "" => Ok(false),
        text if text.eq_ignore_ascii_case(word) => Ok(true),
        text => bail!("`{text}` is not a flag, use `{word}` or leave the field empty"),
    }
}

/// Converts a weight and its unit to whole grams. An empty weight is 0 g, an empty unit means
/// grams.
fn to_grams(weight: &str, unit: &str) -> Result<Grams> {
    let value: f64 = match weight {
        "" => 0.0,
        text => text
            .parse()
            .with_context(|| format!("`{text}` is not a weight"))?,
    };
    let factor = match unit.to_ascii_lowercase().as_str() {
        // lighterpack writes the full names, and older files the short ones.
        "" | "gram" | "g" => 1.0,
        "ounce" | "oz" => GRAMS_PER_OUNCE,
        "pound" | "lb" => GRAMS_PER_POUND,
        "kilogram" | "kg" => GRAMS_PER_KILOGRAM,
        other => bail!("`{other}` is not a unit, use gram, ounce, pound or kilogram"),
    };
    let grams = (value * factor).round();
    anyhow::ensure!(
        (0.0..=f64::from(u32::MAX)).contains(&grams),
        "the weight `{weight}` is out of range"
    );
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the range check above makes the cast exact"
    )]
    Ok(Grams::new(grams as u32))
}

/// Gives the name of the list: the option, or the file stem with every run of `_` as one space.
pub(crate) fn list_name(file: &Path, option: Option<&str>) -> Result<String> {
    let name = if let Some(name) = option {
        name.trim().to_owned()
    } else {
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .with_context(|| format!("{} has no usable file name", file.display()))?;
        stem.split('_')
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_owned()
    };
    anyhow::ensure!(!name.is_empty(), "the list name is empty, use --name");
    Ok(name)
}
