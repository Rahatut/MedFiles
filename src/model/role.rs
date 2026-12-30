/// The three kinds of account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Role {
    Admin,
    Medical,
    Support,
}

impl Role {
    pub const ALL: [Role; 3] = [Role::Admin, Role::Medical, Role::Support];

    pub fn label(self) -> &'static str {
        match self {
            Role::Admin => "Admin",
            Role::Medical => "Medical staff",
            Role::Support => "Support staff",
        }
    }

    pub fn credentials_file(self) -> &'static str {
        match self {
            Role::Admin => "Admin_credentials.txt",
            Role::Medical => "Medical_credentials.txt",
            Role::Support => "Support_credentials.txt",
        }
    }
}

/// Who is logged in.
#[derive(Debug, Clone)]
pub struct Session {
    pub role: Role,
    pub username: String,
}
