//! The pages behind each sidebar entry, and which role sees which.

mod account;
mod ambulances;
mod appointments;
mod billing;
mod dashboard;
mod patients;
mod staff;

use crate::model::{Role, Session};

use super::form_page::FormPage;
use super::page::Page;
use super::table::TablePage;

pub fn for_session(session: &Session) -> Vec<Box<dyn Page>> {
    let dashboard: Box<dyn Page> = Box::new(dashboard::Dashboard::default());
    let account: Box<dyn Page> = Box::new(FormPage::new(account::ChangePassword::new(session)));
    let middle: Vec<Box<dyn Page>> = match session.role {
        Role::Admin => vec![
            Box::new(TablePage::new(staff::StaffTable::new(Role::Medical))),
            Box::new(TablePage::new(staff::StaffTable::new(Role::Support))),
            Box::new(TablePage::new(ambulances::AmbulanceTable::new(Role::Admin))),
        ],
        Role::Medical => vec![
            Box::new(TablePage::new(patients::PatientTable::default())),
            Box::new(TablePage::new(appointments::AppointmentTable::new(
                Role::Medical,
            ))),
        ],
        Role::Support => vec![
            Box::new(TablePage::new(appointments::AppointmentTable::new(
                Role::Support,
            ))),
            Box::new(TablePage::new(ambulances::AmbulanceTable::new(
                Role::Support,
            ))),
            Box::new(FormPage::new(billing::LabBill)),
            Box::new(FormPage::new(billing::CabinBill)),
            Box::new(TablePage::new(billing::History::default())),
        ],
    };
    std::iter::once(dashboard)
        .chain(middle)
        .chain([account])
        .collect()
}
