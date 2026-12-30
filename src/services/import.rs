use std::fs;
use std::path::Path;

use crate::error::{Error, Result};

fn is_data_file(name: &str) -> bool {
    matches!(
        name,
        "Admin_credentials.txt"
            | "Medical_credentials.txt"
            | "Support_credentials.txt"
            | "doctors.csv"
            | "staff.csv"
            | "ambulance_services.csv"
            | "bill.txt"
            | "cabin_bill.txt"
            | "patient_ids.txt"
    ) || name.ends_with("_patient.csv")
        || name.ends_with("_appointments.csv")
}

fn copy_tree(from: &Path, to: &Path, copied: &mut Vec<String>) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target, copied)?;
        } else if entry.file_type()?.is_file() && !target.exists() {
            fs::copy(entry.path(), &target)?;
            copied.push(target.display().to_string());
        }
    }
    Ok(())
}

/// Copies the data of an older MedFiles folder. Existing files are never
/// overwritten. Returns the files that were copied.
pub fn import_data(from: &Path, to: &Path) -> Result<Vec<String>> {
    if !from.is_dir() {
        return Err(Error::invalid(format!(
            "{} is not a folder.",
            from.display()
        )));
    }
    fs::create_dir_all(to)?;
    let mut copied = Vec::new();
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let target = to.join(&name);
        if name == "Patients" && entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target, &mut copied)?;
        } else if is_data_file(&name) && entry.file_type()?.is_file() && !target.exists() {
            fs::copy(entry.path(), &target)?;
            copied.push(target.display().to_string());
        }
    }
    Ok(copied)
}
