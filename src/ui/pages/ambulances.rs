use crate::error::{Error, Result};
use crate::model::{Ambulance, AmbulanceStatus, Role};
use crate::ui::form::{Field, Form};
use crate::ui::page::{Context, Dialog, Notice, Outcome};
use crate::ui::table::TableSource;

/// Admins maintain the fleet; support staff book and release.
pub struct AmbulanceTable {
    role: Role,
    ambulances: Vec<Ambulance>,
    target: String,
}

impl AmbulanceTable {
    pub fn new(role: Role) -> Self {
        AmbulanceTable {
            role,
            ambulances: Vec::new(),
            target: String::new(),
        }
    }
}

impl TableSource for AmbulanceTable {
    fn name(&self) -> &'static str {
        "Ambulances"
    }

    fn columns(&self) -> &'static [(&'static str, u16)] {
        &[("Number", 2), ("Contact", 2), ("Status", 1)]
    }

    fn actions(&self) -> &'static [(char, &'static str)] {
        match self.role {
            Role::Admin => &[('a', "Add"), ('e', "Edit contact"), ('d', "Delete")],
            _ => &[('b', "Book"), ('r', "Release")],
        }
    }

    fn empty_message(&self) -> &'static str {
        "No ambulances registered."
    }

    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>> {
        self.ambulances = context.services.ambulances.list()?;
        Ok(self
            .ambulances
            .iter()
            .map(|a| {
                let mark = match a.status {
                    AmbulanceStatus::Unbooked => "● Free",
                    AmbulanceStatus::Booked => "○ Booked",
                };
                vec![a.number.clone(), a.contact.clone(), mark.to_string()]
            })
            .collect())
    }

    fn act(&mut self, key: char, selected: Option<usize>, context: &Context) -> Result<Outcome> {
        if key == 'a' {
            let form = Form::new(
                "New ambulance",
                "Add",
                vec![
                    Field::text("Number").max(30),
                    Field::text("Contact").max(20),
                ],
            );
            return Ok(Outcome::Open(Dialog::Form { id: "add", form }));
        }
        let Some(ambulance) = selected.and_then(|i| self.ambulances.get(i)).cloned() else {
            return Ok(Outcome::Handled);
        };
        let number = ambulance.number.clone();
        self.target = number.clone();
        let service = &context.services.ambulances;
        match key {
            'e' => Ok(Outcome::Open(Dialog::Form {
                id: "edit",
                form: Form::new(
                    format!("Ambulance {number}"),
                    "Save",
                    vec![Field::text("Contact").max(20).with(&ambulance.contact)],
                ),
            })),
            'd' => Ok(Outcome::Open(Dialog::Confirm {
                id: "delete",
                message: format!("Delete ambulance {number}?"),
            })),
            'b' => {
                service.set_status(&number, AmbulanceStatus::Booked)?;
                Ok(Outcome::Notify(Notice::success(format!(
                    "Booked {number}."
                ))))
            }
            'r' => {
                service.set_status(&number, AmbulanceStatus::Unbooked)?;
                Ok(Outcome::Notify(Notice::success(format!(
                    "Released {number}."
                ))))
            }
            _ => Ok(Outcome::Handled),
        }
    }

    fn submit(&mut self, id: &str, form: Option<&Form>, context: &Context) -> Result<Notice> {
        let service = &context.services.ambulances;
        match (id, form) {
            ("add", Some(form)) => {
                service.add(form.value(0), form.value(1))?;
                Ok(Notice::success("Ambulance added."))
            }
            ("edit", Some(form)) => {
                service.set_contact(&self.target, form.value(0))?;
                Ok(Notice::success("Contact updated."))
            }
            ("delete", _) => {
                service.remove(&self.target)?;
                Ok(Notice::success("Ambulance deleted."))
            }
            _ => Err(Error::invalid("Unknown action.")),
        }
    }
}
