use chrono::Local;

use crate::error::{Error, Result};
use crate::model::{BillKind, BillRecord, CABINS, LAB_TESTS, validate};
use crate::storage::Store;

const NAME_LINE: &str = "Patient's name:";
const CONTACT_LINE: &str = "Patient's contact number:";
const DATE_LINE: &str = "Date:";
const TOTAL_LINE: &str = "Total Bill:";
const MAX_DAYS: u32 = 365;

/// Bills are appended to `bill.txt` and `cabin_bill.txt`.
pub struct BillingService {
    store: Store,
}

pub fn lab_total(chosen: &[bool]) -> u64 {
    LAB_TESTS
        .iter()
        .zip(chosen)
        .filter(|(_, chosen)| **chosen)
        .map(|(test, _)| test.price)
        .sum()
}

pub fn cabin_total(days: &[u32]) -> u64 {
    CABINS
        .iter()
        .zip(days)
        .map(|(cabin, days)| cabin.daily_rate * u64::from(*days))
        .sum()
}

impl BillingService {
    pub fn new(store: Store) -> Self {
        BillingService { store }
    }

    pub fn lab_bill(&self, name: &str, contact: &str, chosen: &[bool]) -> Result<u64> {
        let items: Vec<String> = LAB_TESTS
            .iter()
            .zip(chosen)
            .filter(|(_, chosen)| **chosen)
            .map(|(t, _)| format!("{}: 1 x {} = {} taka", t.bill_name, t.price, t.price))
            .collect();
        if items.is_empty() {
            return Err(Error::invalid("Select at least one test."));
        }
        self.append(BillKind::Lab, name, contact, &items, lab_total(chosen))
    }

    pub fn cabin_bill(&self, name: &str, contact: &str, days: &[u32]) -> Result<u64> {
        if days.iter().any(|d| *d > MAX_DAYS) {
            return Err(Error::invalid(format!(
                "Days cannot be more than {MAX_DAYS}."
            )));
        }
        let items: Vec<String> = CABINS
            .iter()
            .zip(days)
            .filter(|(_, days)| **days > 0)
            .map(|(c, d)| {
                let cost = c.daily_rate * u64::from(*d);
                format!("{}: {d} days x {} = {cost} taka", c.name, c.daily_rate)
            })
            .collect();
        if items.is_empty() {
            return Err(Error::invalid(
                "Enter the number of days for at least one bed type.",
            ));
        }
        self.append(BillKind::Cabin, name, contact, &items, cabin_total(days))
    }

    fn append(
        &self,
        kind: BillKind,
        name: &str,
        contact: &str,
        items: &[String],
        total: u64,
    ) -> Result<u64> {
        let name = validate::text("Patient name", name, 60)?;
        let contact = validate::contact(contact)?;
        let date = Local::now().format("%Y/%m/%d").to_string();
        // Keep the layout of each file as the C version wrote it.
        let indent = if kind == BillKind::Cabin { "\t\t" } else { "" };
        let mut lines = vec![
            format!("{NAME_LINE} {name}"),
            format!("{CONTACT_LINE} {contact}"),
            format!("{DATE_LINE} {date}"),
        ];
        lines.extend_from_slice(items);
        lines.push(format!("{TOTAL_LINE} {total} taka"));

        let mut text = String::from("\n\n");
        for line in lines {
            text.push_str(&format!("{indent}{line}\n"));
        }
        self.store
            .locked(|| self.store.append_text(kind.file(), &text))?;
        Ok(total)
    }

    /// Every bill, newest first within each file.
    pub fn history(&self) -> Result<Vec<BillRecord>> {
        let mut records = Vec::new();
        for kind in [BillKind::Lab, BillKind::Cabin] {
            let mut bills = parse(kind, &self.store.read_text(kind.file())?);
            bills.reverse();
            records.append(&mut bills);
        }
        // Stable sort: bills without a date (from the C version) go last.
        records.sort_by(|a, b| b.date.cmp(&a.date));
        Ok(records)
    }
}

fn parse(kind: BillKind, text: &str) -> Vec<BillRecord> {
    let mut records: Vec<BillRecord> = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(name) = line.strip_prefix(NAME_LINE) {
            records.push(BillRecord {
                kind,
                patient: name.trim().to_string(),
                contact: String::new(),
                date: String::new(),
                total: 0,
                items: Vec::new(),
            });
        } else if let Some(record) = records.last_mut() {
            if let Some(value) = line.strip_prefix(CONTACT_LINE) {
                record.contact = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix(DATE_LINE) {
                record.date = value.trim().to_string();
            } else if let Some(value) = line.strip_prefix(TOTAL_LINE) {
                let number = value.split_whitespace().next().unwrap_or_default();
                record.total = number.parse().unwrap_or(0);
            } else {
                record.items.push(line.to_string());
            }
        }
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_bills_written_by_the_c_version() {
        let text = "\n\n\t\tPatient's name: Dan\n\t\tPatient's contact number: 019\n\
                    \t\tNormal Cabin: 4 days x 1500 = 6000 taka\n\t\tTotal Bill: 6000 taka\n\n";
        let bills = parse(BillKind::Cabin, text);
        assert_eq!(bills.len(), 1);
        assert_eq!((bills[0].patient.as_str(), bills[0].total), ("Dan", 6000));
        assert_eq!(bills[0].items.len(), 1);
    }

    #[test]
    fn totals() {
        assert_eq!(lab_total(&[true, false, true, false, false]), 3500);
        assert_eq!(cabin_total(&[1, 2, 0]), 6000);
    }
}
