//! Business rules. The interface calls these and never touches files itself.

mod ambulances;
mod appointments;
mod auth;
mod billing;
mod import;
mod patients;
mod prescriptions;
mod staff;

pub use ambulances::AmbulanceService;
pub use appointments::AppointmentService;
pub use auth::AuthService;
pub use billing::{BillingService, cabin_total, lab_total};
pub use import::import_data;
pub use patients::{PatientInput, PatientService};
pub use prescriptions::{NOTE_SECTIONS, Prescription, PrescriptionService};
pub use staff::StaffService;

use crate::storage::Store;

/// One of each service, all sharing the same data folder.
pub struct Services {
    pub store: Store,
    pub auth: AuthService,
    pub staff: StaffService,
    pub patients: PatientService,
    pub appointments: AppointmentService,
    pub ambulances: AmbulanceService,
    pub billing: BillingService,
    pub prescriptions: PrescriptionService,
}

impl Services {
    pub fn new(store: Store) -> Self {
        Services {
            auth: AuthService::new(store.clone()),
            staff: StaffService::new(store.clone()),
            patients: PatientService::new(store.clone()),
            appointments: AppointmentService::new(store.clone()),
            ambulances: AmbulanceService::new(store.clone()),
            billing: BillingService::new(store.clone()),
            prescriptions: PrescriptionService::new(store.clone()),
            store,
        }
    }
}
