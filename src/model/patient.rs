use crate::storage::Record;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Patient {
    pub name: String,
    pub age: String,
    pub gender: String,
    pub contact: String,
    /// Registration date, DD/MM/YYYY.
    pub registered: String,
    /// Empty for rows written by the C version until first loaded.
    pub id: String,
}

impl Record for Patient {
    const HEADER: Option<&'static [&'static str]> =
        Some(&["Name", "Age", "Gender", "Contact", "Date", "ID"]);

    fn from_fields(mut fields: Vec<String>) -> Self {
        fields.resize(6, String::new());
        let mut next = fields.into_iter();
        let mut take = || next.next().unwrap_or_default();
        Patient {
            name: take(),
            age: take(),
            gender: take(),
            contact: take(),
            registered: take(),
            id: take(),
        }
    }

    fn to_fields(&self) -> Vec<String> {
        [
            &self.name,
            &self.age,
            &self.gender,
            &self.contact,
            &self.registered,
            &self.id,
        ]
        .map(Clone::clone)
        .to_vec()
    }

    /// The C version wrote a header without the ID column.
    fn is_header(fields: &[String]) -> bool {
        fields.len() >= 5 && fields[0] == "Name" && fields[1] == "Age" && fields[4] == "Date"
    }
}
