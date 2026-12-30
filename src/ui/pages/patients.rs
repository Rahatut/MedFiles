use std::path::PathBuf;

use crate::error::{Error, Result};
use crate::model::{Patient, Role};
use crate::services::{NOTE_SECTIONS, PatientInput};
use crate::ui::form::{Field, Form};
use crate::ui::page::{Context, Dialog, Notice, Outcome};
use crate::ui::table::TableSource;

/// The logged-in doctor's patients.
#[derive(Default)]
pub struct PatientTable {
    patients: Vec<Patient>,
    /// The patient a dialog refers to.
    target: Option<Patient>,
    prescriptions: Vec<PathBuf>,
}

fn patient_form(title: &str, submit: &str, patient: &Patient) -> Form {
    let genders = ["Female", "Male", "Other"].map(String::from).to_vec();
    Form::new(
        title,
        submit,
        vec![
            Field::text("Name").max(60).with(&patient.name),
            Field::digits("Age").with(&patient.age),
            Field::choice("Gender", genders).with(&patient.gender),
            Field::text("Contact").max(20).with(&patient.contact),
        ],
    )
}

fn input(form: &Form) -> PatientInput {
    PatientInput {
        name: form.value(0).into(),
        age: form.value(1).into(),
        gender: form.choice(2).into(),
        contact: form.value(3).into(),
    }
}

impl TableSource for PatientTable {
    fn name(&self) -> &'static str {
        "Patients"
    }

    fn columns(&self) -> &'static [(&'static str, u16)] {
        &[
            ("ID", 5),
            ("Name", 16),
            ("Age", 3),
            ("Gender", 6),
            ("Contact", 11),
            ("Registered", 10),
        ]
    }

    fn actions(&self) -> &'static [(char, &'static str)] {
        &[
            ('a', "Add"),
            ('e', "Edit"),
            ('p', "Prescribe"),
            ('v', "PDFs"),
            ('s', "Sort"),
            ('d', "Delete"),
        ]
    }

    fn empty_message(&self) -> &'static str {
        "No patients yet. Press a to add one."
    }

    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>> {
        // Keep the chosen order across reloads.
        let order: Vec<String> = self.patients.iter().map(|p| p.id.clone()).collect();
        self.patients = context.services.patients.list(&context.session.username)?;
        self.patients.sort_by_key(|p| {
            order
                .iter()
                .position(|id| *id == p.id)
                .unwrap_or(usize::MAX)
        });
        Ok(self.patients.iter().map(row).collect())
    }

    fn act(&mut self, key: char, selected: Option<usize>, context: &Context) -> Result<Outcome> {
        if key == 'a' {
            let form = patient_form("New patient", "Add", &Patient::default());
            return Ok(Outcome::Open(Dialog::Form { id: "add", form }));
        }
        if key == 's' {
            // Toggle between name order and registration order.
            let by_name = self
                .patients
                .iter()
                .map(|p| p.name.to_lowercase())
                .is_sorted();
            if by_name {
                self.patients.sort_by_key(|p| date_key(&p.registered));
            } else {
                self.patients.sort_by_key(|p| p.name.to_lowercase());
            }
            let order = if by_name { "registration date" } else { "name" };
            return Ok(Outcome::Notify(Notice::success(format!(
                "Sorted by {order}."
            ))));
        }
        let Some(patient) = selected.and_then(|i| self.patients.get(i)).cloned() else {
            return Ok(Outcome::Handled);
        };
        self.target = Some(patient.clone());
        let dialog = match key {
            'e' | '\n' => Dialog::Form {
                id: "edit",
                form: patient_form("Edit patient", "Save", &patient),
            },
            'p' => Dialog::Form {
                id: "prescribe",
                form: Form::new(
                    format!("Prescription for {}", patient.name),
                    "Create PDF",
                    NOTE_SECTIONS.iter().map(|s| Field::area(*s)).collect(),
                ),
            },
            'v' => {
                self.prescriptions = context.services.prescriptions.list(&patient.id)?;
                if self.prescriptions.is_empty() {
                    let text = format!("No prescriptions for {} yet.", patient.name);
                    return Ok(Outcome::Notify(Notice::success(text)));
                }
                let names = self
                    .prescriptions
                    .iter()
                    .filter_map(|p| Some(p.file_name()?.to_string_lossy().into_owned()))
                    .collect();
                Dialog::Form {
                    id: "open",
                    form: Form::new(
                        format!("Prescriptions of {}", patient.name),
                        "Open",
                        vec![Field::choice("File", names)],
                    ),
                }
            }
            'd' => Dialog::Confirm {
                id: "delete",
                message: format!(
                    "Delete {} from your list? Their PDFs are kept.",
                    patient.name
                ),
            },
            _ => return Ok(Outcome::Ignored),
        };
        Ok(Outcome::Open(dialog))
    }

    fn submit(&mut self, id: &str, form: Option<&Form>, context: &Context) -> Result<Notice> {
        let doctor = &context.session.username;
        let patients = &context.services.patients;
        let target = || {
            self.target
                .clone()
                .ok_or_else(|| Error::invalid("No patient selected."))
        };
        match (id, form) {
            ("add", Some(form)) => {
                let patient = patients.add(doctor, &input(form))?;
                Ok(Notice::success(format!(
                    "Added {} as {}.",
                    patient.name, patient.id
                )))
            }
            ("edit", Some(form)) => {
                patients.update(doctor, &target()?.id, &input(form))?;
                Ok(Notice::success("Patient updated."))
            }
            ("delete", _) => {
                patients.remove(doctor, &target()?.id)?;
                Ok(Notice::success("Patient deleted."))
            }
            ("prescribe", Some(form)) => {
                let notes: Vec<String> = (0..NOTE_SECTIONS.len())
                    .map(|i| form.value(i).to_string())
                    .collect();
                let name = context
                    .services
                    .staff
                    .find(Role::Medical, doctor)?
                    .map_or_else(|| doctor.clone(), |d| d.display_name());
                let made = context
                    .services
                    .prescriptions
                    .create(&name, &target()?, &notes)?;
                let file = made.path.file_name().unwrap_or_default().to_string_lossy();
                Ok(if made.replaced_characters {
                    Notice::error(format!("Saved {file}, but some characters became '?'."))
                } else {
                    Notice::success(format!("Saved {file}. Press v to open it."))
                })
            }
            ("open", Some(form)) => {
                let path = self
                    .prescriptions
                    .get(form.selected(0))
                    .ok_or_else(|| Error::invalid("No file selected."))?;
                open::that_detached(path).map_err(|_| {
                    Error::invalid(format!("No PDF viewer. The file is {}", path.display()))
                })?;
                Ok(Notice::success("Opened in your PDF viewer."))
            }
            _ => Err(Error::invalid("Unknown action.")),
        }
    }
}

fn row(p: &Patient) -> Vec<String> {
    [&p.id, &p.name, &p.age, &p.gender, &p.contact, &p.registered]
        .map(Clone::clone)
        .to_vec()
}

/// DD/MM/YYYY reordered so that text comparison follows the calendar.
fn date_key(date: &str) -> String {
    date.rsplit('/').collect()
}
