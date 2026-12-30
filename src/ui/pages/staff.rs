use crate::error::{Error, Result};
use crate::model::{Role, StaffMember};
use crate::ui::form::{Field, Form};
use crate::ui::page::{Context, Dialog, Notice, Outcome};
use crate::ui::table::TableSource;

/// Admin management of doctor or support staff accounts.
pub struct StaffTable {
    role: Role,
    members: Vec<StaffMember>,
    target: String,
}

impl StaffTable {
    pub fn new(role: Role) -> Self {
        StaffTable {
            role,
            members: Vec::new(),
            target: String::new(),
        }
    }
}

impl TableSource for StaffTable {
    fn name(&self) -> &'static str {
        match self.role {
            Role::Medical => "Doctors",
            _ => "Support staff",
        }
    }

    fn columns(&self) -> &'static [(&'static str, u16)] {
        &[("User ID", 2), ("First name", 3), ("Last name", 3)]
    }

    fn actions(&self) -> &'static [(char, &'static str)] {
        &[
            ('a', "Add"),
            ('e', "Rename"),
            ('p', "Reset password"),
            ('d', "Remove"),
        ]
    }

    fn empty_message(&self) -> &'static str {
        "No accounts yet. Press a to add one."
    }

    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>> {
        self.members = context.services.staff.list(self.role)?;
        Ok(self
            .members
            .iter()
            .map(|m| vec![m.user_id.clone(), m.first_name.clone(), m.last_name.clone()])
            .collect())
    }

    fn act(&mut self, key: char, selected: Option<usize>, _context: &Context) -> Result<Outcome> {
        if key == 'a' {
            let form = Form::new(
                "New account",
                "Create",
                vec![
                    Field::text("First name").max(40),
                    Field::text("Last name").max(40),
                    Field::text("User ID").max(19),
                    Field::password("Password (8+)"),
                ],
            );
            return Ok(Outcome::Open(Dialog::Form { id: "add", form }));
        }
        let Some(member) = selected.and_then(|i| self.members.get(i)).cloned() else {
            return Ok(Outcome::Handled);
        };
        self.target = member.user_id.clone();
        let dialog = match key {
            'e' | '\n' => Dialog::Form {
                id: "rename",
                form: Form::new(
                    format!("Rename {}", member.user_id),
                    "Save",
                    vec![
                        Field::text("First name").max(40).with(&member.first_name),
                        Field::text("Last name").max(40).with(&member.last_name),
                    ],
                ),
            },
            'p' => Dialog::Form {
                id: "password",
                form: Form::new(
                    format!("New password for {}", member.user_id),
                    "Reset",
                    vec![Field::password("Password (8+)")],
                ),
            },
            'd' => Dialog::Confirm {
                id: "remove",
                message: format!("Remove the account '{}'?", member.user_id),
            },
            _ => return Ok(Outcome::Ignored),
        };
        Ok(Outcome::Open(dialog))
    }

    fn submit(&mut self, id: &str, form: Option<&Form>, context: &Context) -> Result<Notice> {
        let staff = &context.services.staff;
        match (id, form) {
            ("add", Some(form)) => {
                let member = StaffMember {
                    first_name: form.value(0).into(),
                    last_name: form.value(1).into(),
                    user_id: form.value(2).into(),
                };
                staff.add(self.role, member, form.value(3))?;
                Ok(Notice::success("Account created."))
            }
            ("rename", Some(form)) => {
                staff.rename(self.role, &self.target, form.value(0), form.value(1))?;
                Ok(Notice::success("Name updated."))
            }
            ("password", Some(form)) => {
                context
                    .services
                    .auth
                    .reset_password(self.role, &self.target, form.value(0))?;
                Ok(Notice::success("Password reset."))
            }
            ("remove", _) => {
                staff.remove(self.role, &self.target)?;
                Ok(Notice::success("Account removed."))
            }
            _ => Err(Error::invalid("Unknown action.")),
        }
    }
}
