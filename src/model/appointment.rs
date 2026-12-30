use chrono::{NaiveDate, NaiveTime};

use crate::storage::Record;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Appointment {
    pub patient: String,
    pub contact: String,
    /// YYYY/MM/DD
    pub date: String,
    /// HH:MM
    pub time: String,
    pub description: String,
}

impl Appointment {
    /// `None` if the stored text is not a date (old files were not validated).
    pub fn day(&self) -> Option<NaiveDate> {
        NaiveDate::parse_from_str(self.date.trim(), "%Y/%m/%d").ok()
    }

    pub fn clock(&self) -> Option<NaiveTime> {
        NaiveTime::parse_from_str(self.time.trim(), "%H:%M").ok()
    }
}

impl Record for Appointment {
    const HEADER: Option<&'static [&'static str]> =
        Some(&["Patient Name", "Contact", "Date", "Time", "Description"]);

    fn from_fields(mut fields: Vec<String>) -> Self {
        // Old files did not quote commas, so a description may span columns.
        if fields.len() > 5 {
            let rest = fields.split_off(4).join(",");
            fields.push(rest);
        }
        fields.resize(5, String::new());
        let mut next = fields.into_iter();
        let mut take = || next.next().unwrap_or_default();
        Appointment {
            patient: take(),
            contact: take(),
            date: take(),
            time: take(),
            description: take(),
        }
    }

    fn to_fields(&self) -> Vec<String> {
        [
            &self.patient,
            &self.contact,
            &self.date,
            &self.time,
            &self.description,
        ]
        .map(Clone::clone)
        .to_vec()
    }
}
