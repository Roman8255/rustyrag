//! Spreadsheets and CSV. Every row becomes one line, "column: value; column: value",
//! so that a found row can be understood on its own.
use crate::office::{check_zip, damaged};
use crate::MAX_TEXT;
use calamine::{Data, DataRef, ExcelDateTime, Ods, Reader, Xls, Xlsx};
use rustyrag_core::{Page, Problem};
use std::collections::BTreeMap;
use std::io::Cursor;

const MAX_CELLS: usize = 1_000_000;

/// The filled cells of a sheet: row number, then (column number, value) left to right.
pub type Rows = BTreeMap<u32, Vec<(u32, String)>>;

pub fn workbook(ext: &str, bytes: Vec<u8>) -> Result<Vec<Page>, Problem> {
    let sheets = workbook_rows(ext, bytes)?;
    Ok(sheets.into_iter().filter_map(|(n, r)| page(n, r)).collect())
}

/// The sheets by name, cell by cell.
pub fn workbook_rows(ext: &str, bytes: Vec<u8>) -> Result<Vec<(String, Rows)>, Problem> {
    let zipped = bytes.starts_with(b"PK");
    if zipped {
        check_zip(&bytes)?;
    }
    let data = Cursor::new(bytes);
    match (ext, zipped) {
        ("ods", _) => dense(Ods::new(data).map_err(damaged)?),
        (_, true) | ("xlsx", _) => xlsx(Xlsx::new(data).map_err(damaged)?),
        _ => dense(Xls::new(data).map_err(damaged)?),
    }
}

/// XLSX is read cell by cell: two far-apart cells must not allocate everything between them.
fn xlsx(mut book: Xlsx<Cursor<Vec<u8>>>) -> Result<Vec<(String, Rows)>, Problem> {
    let mut pages = Vec::new();
    let (mut cells, mut size) = (0, 0);
    for name in book.sheet_names() {
        // Chart sheets have no cells.
        let Ok(mut reader) = book.worksheet_cells_reader(&name) else {
            continue;
        };
        let mut rows = Rows::new();
        while let Some(cell) = reader.next_cell().map_err(damaged)? {
            let value = match cell.get_value() {
                DataRef::Int(v) => v.to_string(),
                DataRef::Float(v) => number(*v),
                DataRef::String(v) => one_line(v),
                DataRef::SharedString(v) => one_line(v),
                DataRef::Bool(v) => yes_no(*v),
                DataRef::DateTime(v) => date(v),
                DataRef::DateTimeIso(v) | DataRef::DurationIso(v) => v.clone(),
                DataRef::Error(_) | DataRef::Empty => continue,
            };
            if value.is_empty() {
                continue;
            }
            cells += 1;
            size += value.len();
            if cells > MAX_CELLS || size > MAX_TEXT {
                return Err(Problem::Unreadable("the spreadsheet is too large".into()));
            }
            let (row, column) = cell.get_position();
            rows.entry(row).or_default().push((column, value));
        }
        pages.push((name, rows));
    }
    Ok(pages)
}

fn dense<R>(mut book: R) -> Result<Vec<(String, Rows)>, Problem>
where
    R: Reader<Cursor<Vec<u8>>>,
    R::Error: std::fmt::Display,
{
    let mut pages = Vec::new();
    let (mut cells, mut size) = (0, 0);
    for name in book.sheet_names() {
        let range = book.worksheet_range(&name).map_err(damaged)?;
        let mut rows = Rows::new();
        for (row, column, value) in range.used_cells() {
            let value = match value {
                Data::Int(v) => v.to_string(),
                Data::Float(v) => number(*v),
                Data::String(v) => one_line(v),
                Data::Bool(v) => yes_no(*v),
                Data::DateTime(v) => date(v),
                Data::DateTimeIso(v) | Data::DurationIso(v) => v.clone(),
                Data::Error(_) | Data::Empty => continue,
            };
            if value.is_empty() {
                continue;
            }
            cells += 1;
            size += value.len();
            if cells > MAX_CELLS || size > MAX_TEXT {
                return Err(Problem::Unreadable("the spreadsheet is too large".into()));
            }
            rows.entry(row as u32)
                .or_default()
                .push((column as u32, value));
        }
        pages.push((name, rows));
    }
    Ok(pages)
}

fn page(name: String, rows: Rows) -> Option<Page> {
    let text = lines(rows);
    if text.is_empty() {
        return None;
    }
    Some(Page {
        number: None,
        label: Some(name),
        text,
        places: Vec::new(),
    })
}

/// The column names are the first row with two or more cells, all of them words.
/// Rows above it (a title, a date of printing) are kept as they are.
fn lines(mut rows: Rows) -> String {
    for row in rows.values_mut() {
        row.sort_by_key(|c| c.0);
    }
    let header = rows
        .iter()
        .take(15)
        .find(|(_, r)| r.len() >= 2)
        .filter(|(_, r)| r.iter().all(|(_, v)| !looks_like_number(v)))
        .map(|(&i, _)| i);
    let names: BTreeMap<u32, String> = header
        .map(|i| rows[&i].iter().cloned().collect())
        .unwrap_or_default();
    let mut out = String::new();
    let mut data_rows = 0;
    for (i, row) in &rows {
        if Some(*i) == header {
            continue;
        }
        let under_header = header.is_some_and(|h| *i > h);
        data_rows += u32::from(under_header);
        let parts: Vec<String> = row
            .iter()
            .map(|(column, value)| match names.get(column) {
                Some(name) if under_header => format!("{}: {value}", name.trim_end_matches(':')),
                _ => value.clone(),
            })
            .collect();
        out.push_str(&parts.join("; "));
        out.push('\n');
        if out.len() > MAX_TEXT {
            break;
        }
    }
    // A table with nothing but its column names is still worth finding.
    if let (Some(h), 0) = (header, data_rows) {
        out.push_str(
            &rows[&h]
                .iter()
                .map(|c| c.1.as_str())
                .collect::<Vec<_>>()
                .join("; "),
        );
    }
    out
}

fn looks_like_number(value: &str) -> bool {
    value.chars().any(|c| c.is_ascii_digit())
        && value
            .chars()
            .all(|c| c.is_ascii_digit() || " .,-+/:€%\u{a0}".contains(c))
}

fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn yes_no(v: bool) -> String {
    if v { "áno" } else { "nie" }.into()
}

/// Without the noise of binary fractions: 0.30000000000000004 is 0.3.
fn number(v: f64) -> String {
    let rounded = format!("{v:.8}");
    if rounded.contains('.') {
        rounded
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    } else {
        rounded
    }
}

/// Dates the way they are written in Slovakia: 5.3.2025.
fn date(v: &ExcelDateTime) -> String {
    if v.is_duration() {
        return number(v.as_f64());
    }
    let value = v.as_f64();
    let (y, mo, d, h, mi, s, _) = v.to_ymd_hms_milli();
    let time = if s == 0 {
        format!("{h}:{mi:02}")
    } else {
        format!("{h}:{mi:02}:{s:02}")
    };
    if (0.0..1.0).contains(&value) {
        time
    } else if (h, mi, s) == (0, 0, 0) {
        format!("{d}.{mo}.{y}")
    } else {
        format!("{d}.{mo}.{y} {time}")
    }
}

pub fn csv(text: &str) -> Vec<Page> {
    vec![Page {
        text: lines(csv_rows(text)),
        ..Page::default()
    }]
}

pub fn csv_rows(text: &str) -> Rows {
    let (text, delimiter) = match text.split_once('\n') {
        // Excel's way of naming the delimiter in the first line.
        Some((first, rest)) if first.starts_with("sep=") => {
            (rest, first[4..].chars().next().unwrap_or(';'))
        }
        _ => (text, delimiter(text)),
    };
    let mut rows = Rows::new();
    for (i, record) in records(text, delimiter, MAX_CELLS).into_iter().enumerate() {
        let cells: Vec<(u32, String)> = record
            .iter()
            .enumerate()
            .map(|(c, v)| (c as u32, one_line(v)))
            .filter(|c| !c.1.is_empty())
            .collect();
        if !cells.is_empty() {
            rows.insert(i as u32, cells);
        }
    }
    rows
}

/// The candidate that splits the most of the first lines into the same number of fields.
/// Semicolon wins a tie: Slovak numbers have decimal commas.
fn delimiter(text: &str) -> char {
    let head = &text[..text.floor_char_boundary(16 * 1024)];
    let mut best = (';', (0, 0));
    for d in [';', '\t', ','] {
        let counts: Vec<usize> = records(head, d, 2000)
            .iter()
            .take(20)
            .map(|r| r.len() - 1)
            .collect();
        let score = counts
            .iter()
            .filter(|&&n| n > 0)
            .map(|n| (counts.iter().filter(|m| *m == n).count(), *n))
            .max()
            .unwrap_or_default();
        if score.0 > best.1 .0 {
            best = (d, score);
        }
    }
    best.0
}

/// Splits into records of fields. Quoted fields may hold the delimiter, quotes ("") and new lines.
fn records(text: &str, delimiter: char, max_fields: usize) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let (mut quoted, mut fields) = (false, 0);
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            if c != '"' {
                field.push(c);
            } else if chars.next_if_eq(&'"').is_some() {
                field.push('"');
            } else {
                quoted = false;
            }
        } else if c == '"' && field.is_empty() {
            quoted = true;
        } else if c == delimiter || c == '\n' {
            record.push(std::mem::take(&mut field));
            fields += 1;
            if c == '\n' {
                all.push(std::mem::take(&mut record));
            }
            if fields >= max_fields {
                return all;
            }
        } else if c != '\r' {
            field.push(c);
        }
    }
    if !field.is_empty() || !record.is_empty() {
        record.push(field);
        all.push(record);
    }
    all
}
