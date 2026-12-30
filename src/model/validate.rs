//! Input rules shared by all services. Each returns the cleaned-up value.

use chrono::{NaiveDate, NaiveTime};

use crate::error::{Error, Result};

/// Trims, removes control characters and checks the length.
pub fn text(label: &str, value: &str, max: usize) -> Result<String> {
    let cleaned: String = value.chars().filter(|c| !c.is_control()).collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        return Err(Error::invalid(format!("{label} is required.")));
    }
    if cleaned.chars().count() > max {
        return Err(Error::invalid(format!(
            "{label} can be at most {max} characters."
        )));
    }
    Ok(cleaned.to_string())
}

/// A phone number: 6 to 15 digits with an optional leading `+`.
pub fn contact(value: &str) -> Result<String> {
    let cleaned: String = value.chars().filter(|c| !matches!(c, ' ' | '-')).collect();
    let digits = cleaned.strip_prefix('+').unwrap_or(&cleaned);
    if !(6..=15).contains(&digits.len()) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Error::invalid(
            "Contact must be a phone number of 6 to 15 digits.",
        ));
    }
    Ok(cleaned)
}

pub fn age(value: &str) -> Result<String> {
    match value.trim().parse::<u32>() {
        Ok(age) if age <= 130 => Ok(age.to_string()),
        _ => Err(Error::invalid("Age must be a whole number from 0 to 130.")),
    }
}

/// Accepts YYYY/MM/DD or YYYY-MM-DD.
pub fn date(value: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(&value.trim().replace('-', "/"), "%Y/%m/%d")
        .map_err(|_| Error::invalid("Date must be a real date written as YYYY/MM/DD."))
}

pub fn time(value: &str) -> Result<NaiveTime> {
    NaiveTime::parse_from_str(value.trim(), "%H:%M")
        .map_err(|_| Error::invalid("Time must be written as HH:MM, 00:00 to 23:59."))
}

/// User IDs become part of file names, so only safe characters are allowed.
pub fn username(value: &str) -> Result<String> {
    let value = value.trim();
    let allowed = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.');
    if !(2..=19).contains(&value.len()) || value.starts_with('.') || !value.chars().all(allowed) {
        return Err(Error::invalid(
            "User ID must be 2 to 19 letters, digits, '.', '_' or '-'.",
        ));
    }
    Ok(value.to_string())
}

pub fn new_password(value: &str) -> Result<()> {
    if !(8..=64).contains(&value.chars().count()) {
        return Err(Error::invalid("Password must be 8 to 64 characters."));
    }
    Ok(())
}
