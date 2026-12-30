use crate::storage::Record;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AmbulanceStatus {
    #[default]
    Unbooked,
    Booked,
}

impl AmbulanceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            AmbulanceStatus::Unbooked => "Unbooked",
            AmbulanceStatus::Booked => "Booked",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Ambulance {
    pub number: String,
    pub contact: String,
    pub status: AmbulanceStatus,
}

impl Record for Ambulance {
    /// The file has never had a header row.
    const HEADER: Option<&'static [&'static str]> = None;

    fn from_fields(mut fields: Vec<String>) -> Self {
        fields.resize(3, String::new());
        let status = if fields[2].trim().eq_ignore_ascii_case("booked") {
            AmbulanceStatus::Booked
        } else {
            AmbulanceStatus::Unbooked
        };
        Ambulance {
            number: fields[0].clone(),
            contact: fields[1].clone(),
            status,
        }
    }

    fn to_fields(&self) -> Vec<String> {
        vec![
            self.number.clone(),
            self.contact.clone(),
            self.status.as_str().into(),
        ]
    }
}
