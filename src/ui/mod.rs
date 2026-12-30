//! The terminal interface.
//!
//! [`app::App`] owns the screen. Each entry in the sidebar is a [`page::Page`];
//! most are a [`table::TablePage`] or a [`form_page::FormPage`] wrapped around a
//! small "source" type that supplies the data and actions.

mod app;
mod form;
mod form_page;
mod page;
mod pages;
mod table;
mod theme;

pub use app::{App, run};
