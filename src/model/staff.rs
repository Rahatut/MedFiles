use crate::storage::Record;

/// A doctor or support staff member. The password lives in the credentials file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StaffMember {
    pub first_name: String,
    pub last_name: String,
    pub user_id: String,
}

impl StaffMember {
    /// Full name, or the user ID when no name was recorded.
    pub fn display_name(&self) -> String {
        let name = format!("{} {}", self.first_name, self.last_name);
        match name.trim() {
            "" => self.user_id.clone(),
            name => name.to_string(),
        }
    }
}

impl Record for StaffMember {
    const HEADER: Option<&'static [&'static str]> = Some(&["First Name", "Last Name", "User ID"]);

    fn from_fields(mut fields: Vec<String>) -> Self {
        fields.resize(3, String::new());
        let mut next = fields.into_iter();
        let mut take = || next.next().unwrap_or_default();
        StaffMember {
            first_name: take(),
            last_name: take(),
            user_id: take(),
        }
    }

    fn to_fields(&self) -> Vec<String> {
        [&self.first_name, &self.last_name, &self.user_id]
            .map(Clone::clone)
            .to_vec()
    }
}
