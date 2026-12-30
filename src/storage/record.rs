use std::io;

use crate::error::{Error, Result};

/// A type stored as one row of a CSV file.
pub trait Record: Sized {
    const HEADER: Option<&'static [&'static str]>;

    fn from_fields(fields: Vec<String>) -> Self;
    fn to_fields(&self) -> Vec<String>;

    fn is_header(fields: &[String]) -> bool {
        Self::HEADER.is_some_and(|header| fields.iter().eq(header.iter()))
    }
}

fn csv_error(error: impl std::fmt::Display) -> Error {
    Error::Io(io::Error::new(
        io::ErrorKind::InvalidData,
        error.to_string(),
    ))
}

pub(super) fn parse<R: Record>(text: &str) -> Result<Vec<R>> {
    let mut reader = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .from_reader(text.as_bytes());
    let mut records = Vec::new();

    for row in reader.records() {
        let fields: Vec<String> = row.map_err(csv_error)?.iter().map(str::to_string).collect();
        let blank = fields.iter().all(|field| field.trim().is_empty());
        if !blank && !R::is_header(&fields) {
            records.push(R::from_fields(fields));
        }
    }
    Ok(records)
}

pub(super) fn render<R: Record>(records: &[R]) -> Result<Vec<u8>> {
    let mut writer = csv::WriterBuilder::new()
        .flexible(true)
        .from_writer(Vec::new());
    if let Some(header) = R::HEADER {
        writer.write_record(header).map_err(csv_error)?;
    }
    for record in records {
        writer.write_record(record.to_fields()).map_err(csv_error)?;
    }
    writer.into_inner().map_err(csv_error)
}
