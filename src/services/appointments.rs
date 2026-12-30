use chrono::{Local, NaiveDateTime};

use crate::error::{Error, Result};
use crate::model::{Appointment, Role, validate};
use crate::services::StaffService;
use crate::storage::Store;

/// Each doctor's diary is `<username>_appointments.csv`.
pub struct AppointmentService {
    store: Store,
    staff: StaffService,
}

fn file_for(doctor: &str) -> String {
    format!("{doctor}_appointments.csv")
}

impl AppointmentService {
    pub fn new(store: Store) -> Self {
        AppointmentService {
            staff: StaffService::new(store.clone()),
            store,
        }
    }

    /// Sorted by date, then time.
    pub fn list(&self, doctor: &str) -> Result<Vec<Appointment>> {
        let mut appointments: Vec<Appointment> = self.store.load(&file_for(doctor))?;
        appointments.sort_by_key(|a| (a.day(), a.clock()));
        Ok(appointments)
    }

    pub fn book(&self, doctor: &str, request: &Appointment) -> Result<()> {
        self.book_at(doctor, request, Local::now().naive_local())
    }

    fn book_at(&self, doctor: &str, request: &Appointment, now: NaiveDateTime) -> Result<()> {
        if self.staff.find(Role::Medical, doctor)?.is_none() {
            return Err(Error::invalid(format!("There is no doctor '{doctor}'.")));
        }
        let day = validate::date(&request.date)?;
        let clock = validate::time(&request.time)?;
        if day.and_time(clock) < now {
            return Err(Error::invalid("Appointments cannot be booked in the past."));
        }
        let description = if request.description.trim().is_empty() {
            String::new()
        } else {
            validate::text("Description", &request.description, 200)?
        };
        let appointment = Appointment {
            patient: validate::text("Patient name", &request.patient, 60)?,
            contact: validate::contact(&request.contact)?,
            date: day.format("%Y/%m/%d").to_string(),
            time: clock.format("%H:%M").to_string(),
            description,
        };
        self.store
            .update(&file_for(doctor), |all: &mut Vec<Appointment>| {
                if all
                    .iter()
                    .any(|a| a.day() == Some(day) && a.clock() == Some(clock))
                {
                    return Err(Error::invalid(
                        "The doctor already has an appointment at that time.",
                    ));
                }
                all.push(appointment);
                Ok(())
            })
    }

    pub fn cancel(&self, doctor: &str, appointment: &Appointment) -> Result<()> {
        self.store
            .update(&file_for(doctor), |all: &mut Vec<Appointment>| {
                let position = all
                    .iter()
                    .position(|a| a == appointment)
                    .ok_or_else(|| Error::invalid("That appointment no longer exists."))?;
                all.remove(position);
                Ok(())
            })
    }

    /// Removes today's and earlier appointments dated before `tomorrow`.
    pub fn clear_past(&self, doctor: &str) -> Result<usize> {
        let today = Local::now().date_naive();
        self.store
            .update(&file_for(doctor), |all: &mut Vec<Appointment>| {
                let before = all.len();
                all.retain(|a| a.day().is_none_or(|day| day >= today));
                Ok(before - all.len())
            })
    }

    pub fn clear_today(&self, doctor: &str) -> Result<usize> {
        let today = Local::now().date_naive();
        self.store
            .update(&file_for(doctor), |all: &mut Vec<Appointment>| {
                let before = all.len();
                all.retain(|a| a.day() != Some(today));
                Ok(before - all.len())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::StaffMember;

    #[test]
    fn rejects_past_and_double_bookings() {
        let dir = std::env::temp_dir().join(format!("medfiles-appt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir).unwrap();
        let doctor = StaffMember {
            first_name: "Sam".into(),
            last_name: "Lee".into(),
            user_id: "sam".into(),
        };
        StaffService::new(store.clone())
            .add(Role::Medical, doctor, "password123")
            .unwrap();
        let service = AppointmentService::new(store);
        let now = validate::date("2030/01/01")
            .unwrap()
            .and_hms_opt(12, 0, 0)
            .unwrap();
        let mut request = Appointment {
            patient: "Bob".into(),
            contact: "01700000000".into(),
            date: "2030-01-01".into(),
            time: "11:00".into(),
            description: "fever, cough".into(),
        };

        assert!(service.book_at("sam", &request, now).is_err(), "past time");
        request.time = "13:00".into();
        service.book_at("sam", &request, now).unwrap();
        assert!(
            service.book_at("sam", &request, now).is_err(),
            "double booking"
        );
        assert!(
            service.book_at("nobody", &request, now).is_err(),
            "unknown doctor"
        );
        assert_eq!(service.list("sam").unwrap()[0].description, "fever, cough");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
