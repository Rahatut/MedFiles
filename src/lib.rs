//! MedFiles: a terminal application for small healthcare centres.
//!
//! The crate is layered so that each part only depends on the ones below it:
//!
//! * [`model`]    plain data types and validation rules
//! * [`storage`]  the CSV and text files on disk
//! * [`services`] business rules (who can be booked, what a bill costs, ...)
//! * [`ui`]       the terminal interface

pub mod error;
pub mod model;
pub mod pdf;
pub mod services;
pub mod storage;
pub mod ui;
