//! Domain types. Each record type knows how to turn itself into a CSV row.

pub mod ambulance;
pub mod appointment;
pub mod billing;
pub mod patient;
pub mod role;
pub mod staff;
pub mod validate;

pub use ambulance::{Ambulance, AmbulanceStatus};
pub use appointment::Appointment;
pub use billing::{BillKind, BillRecord, CABINS, Cabin, LAB_TESTS, LabTest};
pub use patient::Patient;
pub use role::{Role, Session};
pub use staff::StaffMember;
