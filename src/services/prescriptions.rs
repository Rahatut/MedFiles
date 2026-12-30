use std::fs;
use std::path::PathBuf;

use chrono::Local;

use crate::error::{Error, Result};
use crate::model::{Patient, validate};
use crate::pdf::Document;
use crate::storage::Store;

pub const NOTE_SECTIONS: [&str; 7] = [
    "Patient Problem",
    "Past Medical History",
    "Drug History",
    "Allergy Issues",
    "On Examination",
    "Prognosis",
    "Advice",
];

pub struct Prescription {
    pub path: PathBuf,
    /// True if some characters could not be shown in the PDF font.
    pub replaced_characters: bool,
}

/// Prescriptions are PDFs under `Patients/<patient ID>/`.
pub struct PrescriptionService {
    store: Store,
}

impl PrescriptionService {
    pub fn new(store: Store) -> Self {
        PrescriptionService { store }
    }

    fn folder(&self, patient_id: &str) -> Result<PathBuf> {
        // The ID comes from a file, so check it before using it in a path.
        let id = validate::username(patient_id)?;
        Ok(self.store.path("Patients").join(id))
    }

    pub fn create(
        &self,
        doctor_name: &str,
        patient: &Patient,
        notes: &[String],
    ) -> Result<Prescription> {
        if notes.iter().all(|n| n.trim().is_empty()) {
            return Err(Error::invalid("Fill in at least one section."));
        }
        let folder = self.folder(&patient.id)?;
        let now = Local::now();

        let mut document = Document::new();
        document.title("Prescription");
        document.line(&format!("Patient: {}  ({})", patient.name, patient.id));
        document.line(&format!(
            "Age: {}    Gender: {}    Contact: {}",
            patient.age, patient.gender, patient.contact
        ));
        document.line(&format!(
            "Doctor: {doctor_name}    Date: {}",
            now.format("%d/%m/%Y")
        ));
        for (heading, note) in NOTE_SECTIONS.iter().zip(notes) {
            if !note.trim().is_empty() {
                document.gap();
                document.heading(heading);
                document.paragraph(note.trim());
            }
        }
        let replaced_characters = document.replaced_characters();
        let bytes = document.finish();

        self.store.locked(|| {
            fs::create_dir_all(&folder)?;
            // Never overwrite an earlier prescription from the same day.
            let stem = format!("{}_{}", patient.id, now.format("%Y%m%d"));
            let mut path = folder.join(format!("{stem}.pdf"));
            let mut number = 2;
            while path.exists() {
                path = folder.join(format!("{stem}_{number}.pdf"));
                number += 1;
            }
            fs::write(&path, &bytes)?;
            Ok(Prescription {
                path,
                replaced_characters,
            })
        })
    }

    /// Saved PDFs for a patient, newest first.
    pub fn list(&self, patient_id: &str) -> Result<Vec<PathBuf>> {
        let Ok(entries) = fs::read_dir(self.folder(patient_id)?) else {
            return Ok(Vec::new());
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.extension().is_some_and(|x| x == "pdf"))
            .collect();
        files.sort_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok());
        files.reverse();
        Ok(files)
    }
}
