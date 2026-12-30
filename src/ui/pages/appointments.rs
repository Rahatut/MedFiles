use chrono::Local;

use crate::error::{Error, Result};
use crate::model::{Appointment, Role, StaffMember};
use crate::ui::form::{Field, Form};
use crate::ui::page::{Context, Dialog, Notice, Outcome};
use crate::ui::table::TableSource;

/// Doctors see their own diary; support staff manage everyone's.
pub struct AppointmentTable {
    role: Role,
    entries: Vec<(StaffMember, Appointment)>,
    doctors: Vec<StaffMember>,
    target: Option<(StaffMember, Appointment)>,
}

impl AppointmentTable {
    pub fn new(role: Role) -> Self {
        AppointmentTable {
            role,
            entries: Vec::new(),
            doctors: Vec::new(),
            target: None,
        }
    }

    fn doctor_field(&self) -> Field {
        Field::choice(
            "Doctor",
            self.doctors
                .iter()
                .map(|d| format!("{} ({})", d.display_name(), d.user_id))
                .collect(),
        )
    }

    fn chosen_doctor(&self, form: &Form) -> Result<String> {
        self.doctors
            .get(form.selected(0))
            .map(|d| d.user_id.clone())
            .ok_or_else(|| Error::invalid("There are no doctors yet. Ask the admin to add one."))
    }
}

impl TableSource for AppointmentTable {
    fn name(&self) -> &'static str {
        "Appointments"
    }

    fn columns(&self) -> &'static [(&'static str, u16)] {
        &[
            ("Date", 10),
            ("Time", 5),
            ("Patient", 14),
            ("Contact", 11),
            ("Doctor", 13),
            ("Notes", 12),
        ]
    }

    fn actions(&self) -> &'static [(char, &'static str)] {
        match self.role {
            Role::Support => &[
                ('b', "Book"),
                ('c', "Cancel"),
                ('t', "Clear today"),
                ('x', "Clear past"),
            ],
            _ => &[],
        }
    }

    fn empty_message(&self) -> &'static str {
        match self.role {
            Role::Support => "No appointments. Press b to book one.",
            _ => "No appointments scheduled for you.",
        }
    }

    fn rows(&mut self, context: &Context) -> Result<Vec<Vec<String>>> {
        let services = context.services;
        self.doctors = services.staff.list(Role::Medical)?;
        self.entries.clear();
        for doctor in &self.doctors {
            if self.role == Role::Medical && doctor.user_id != context.session.username {
                continue;
            }
            for appointment in services.appointments.list(&doctor.user_id)? {
                self.entries.push((doctor.clone(), appointment));
            }
        }
        self.entries.sort_by_key(|(_, a)| (a.day(), a.clock()));
        Ok(self
            .entries
            .iter()
            .map(|(d, a)| {
                vec![
                    a.date.clone(),
                    a.time.clone(),
                    a.patient.clone(),
                    a.contact.clone(),
                    d.display_name(),
                    a.description.clone(),
                ]
            })
            .collect())
    }

    fn act(&mut self, key: char, selected: Option<usize>, _context: &Context) -> Result<Outcome> {
        let dialog = match key {
            'b' => {
                let today = Local::now().format("%Y/%m/%d").to_string();
                Dialog::Form {
                    id: "book",
                    form: Form::new(
                        "Book appointment",
                        "Book",
                        vec![
                            self.doctor_field(),
                            Field::text("Patient name").max(60),
                            Field::text("Contact").max(20),
                            Field::text("Date").max(10).with(&today),
                            Field::text("Time (HH:MM)").max(5),
                            Field::area("Notes").max(200),
                        ],
                    ),
                }
            }
            't' | 'x' => {
                let (id, title) = if key == 't' {
                    ("today", "Clear today's appointments")
                } else {
                    ("past", "Clear appointments before today")
                };
                Dialog::Form {
                    id,
                    form: Form::new(title, "Clear", vec![self.doctor_field()]),
                }
            }
            'c' | '\n' => {
                let Some(entry) = selected.and_then(|i| self.entries.get(i)).cloned() else {
                    return Ok(Outcome::Handled);
                };
                let (doctor, a) = &entry;
                if key == '\n' {
                    return Ok(Outcome::Open(Dialog::Info {
                        title: "Appointment".into(),
                        lines: vec![
                            format!("Patient: {}", a.patient),
                            format!("Contact: {}", a.contact),
                            format!("Doctor:  {}", doctor.display_name()),
                            format!("When:    {} at {}", a.date, a.time),
                            format!("Notes:   {}", a.description),
                        ],
                    }));
                }
                let message = format!(
                    "Cancel {}'s appointment on {} at {}?",
                    a.patient, a.date, a.time
                );
                self.target = Some(entry);
                Dialog::Confirm {
                    id: "cancel",
                    message,
                }
            }
            _ => return Ok(Outcome::Ignored),
        };
        Ok(Outcome::Open(dialog))
    }

    fn submit(&mut self, id: &str, form: Option<&Form>, context: &Context) -> Result<Notice> {
        let appointments = &context.services.appointments;
        match (id, form) {
            ("book", Some(form)) => {
                let request = Appointment {
                    patient: form.value(1).into(),
                    contact: form.value(2).into(),
                    date: form.value(3).into(),
                    time: form.value(4).into(),
                    description: form.value(5).into(),
                };
                appointments.book(&self.chosen_doctor(form)?, &request)?;
                Ok(Notice::success("Appointment booked."))
            }
            ("today" | "past", Some(form)) => {
                let doctor = self.chosen_doctor(form)?;
                let removed = if id == "today" {
                    appointments.clear_today(&doctor)?
                } else {
                    appointments.clear_past(&doctor)?
                };
                Ok(Notice::success(format!(
                    "Removed {removed} appointment(s)."
                )))
            }
            ("cancel", _) => {
                let (doctor, appointment) = self
                    .target
                    .take()
                    .ok_or_else(|| Error::invalid("No appointment selected."))?;
                appointments.cancel(&doctor.user_id, &appointment)?;
                Ok(Notice::success("Appointment cancelled."))
            }
            _ => Err(Error::invalid("Unknown action.")),
        }
    }
}
