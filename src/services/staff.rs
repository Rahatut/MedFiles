use crate::error::{Error, Result};
use crate::model::{Role, StaffMember, validate};
use crate::services::AuthService;
use crate::storage::Store;

pub struct StaffService {
    store: Store,
    auth: AuthService,
}

fn file_for(role: Role) -> Result<&'static str> {
    match role {
        Role::Medical => Ok("doctors.csv"),
        Role::Support => Ok("staff.csv"),
        Role::Admin => Err(Error::invalid("Administrators have no staff record.")),
    }
}

impl StaffService {
    pub fn new(store: Store) -> Self {
        StaffService {
            auth: AuthService::new(store.clone()),
            store,
        }
    }

    /// Everyone who can log in with this role, with names where recorded.
    pub fn list(&self, role: Role) -> Result<Vec<StaffMember>> {
        let records: Vec<StaffMember> = self.store.load(file_for(role)?)?;
        let mut members: Vec<StaffMember> = Vec::new();
        for username in self.auth.usernames(role)? {
            if members.iter().any(|m| m.user_id == username) {
                continue;
            }
            let member = records
                .iter()
                .find(|r| r.user_id == username)
                .cloned()
                .unwrap_or(StaffMember {
                    user_id: username,
                    ..Default::default()
                });
            members.push(member);
        }
        Ok(members)
    }

    pub fn find(&self, role: Role, user_id: &str) -> Result<Option<StaffMember>> {
        Ok(self.list(role)?.into_iter().find(|m| m.user_id == user_id))
    }

    pub fn add(&self, role: Role, member: StaffMember, password: &str) -> Result<()> {
        let file = file_for(role)?;
        let member = StaffMember {
            first_name: validate::text("First name", &member.first_name, 40)?,
            last_name: validate::text("Last name", &member.last_name, 40)?,
            user_id: validate::username(&member.user_id)?,
        };
        // A reused ID would silently inherit another person's records.
        for suffix in ["_patient.csv", "_appointments.csv"] {
            if self
                .store
                .path(&format!("{}{suffix}", member.user_id))
                .exists()
            {
                return Err(Error::invalid(format!(
                    "Records already exist for '{}'. Choose another user ID.",
                    member.user_id
                )));
            }
        }
        self.auth.create(role, &member.user_id, password)?;
        self.store.update(file, |records: &mut Vec<StaffMember>| {
            records.retain(|r| r.user_id != member.user_id);
            records.push(member);
            Ok(())
        })
    }

    pub fn rename(&self, role: Role, user_id: &str, first: &str, last: &str) -> Result<()> {
        let member = StaffMember {
            first_name: validate::text("First name", first, 40)?,
            last_name: validate::text("Last name", last, 40)?,
            user_id: user_id.to_string(),
        };
        self.store
            .update(file_for(role)?, |records: &mut Vec<StaffMember>| {
                match records.iter_mut().find(|r| r.user_id == member.user_id) {
                    Some(record) => *record = member,
                    None => records.push(member),
                }
                Ok(())
            })
    }

    /// Removes the login and the staff record. Patient files are kept.
    pub fn remove(&self, role: Role, user_id: &str) -> Result<()> {
        let file = file_for(role)?;
        self.auth.remove(role, user_id)?;
        self.store.update(file, |records: &mut Vec<StaffMember>| {
            records.retain(|r| r.user_id != user_id);
            Ok(())
        })
    }
}
