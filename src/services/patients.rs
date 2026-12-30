use std::fs;

use chrono::Local;

use crate::error::{Error, Result};
use crate::model::{Patient, validate};
use crate::storage::Store;

const COUNTER_FILE: &str = "patient_ids.txt";

/// What a doctor types in. The date and ID are filled in by the service.
pub struct PatientInput {
    pub name: String,
    pub age: String,
    pub gender: String,
    pub contact: String,
}

impl PatientInput {
    fn validated(&self) -> Result<Patient> {
        Ok(Patient {
            name: validate::text("Name", &self.name, 60)?,
            age: validate::age(&self.age)?,
            gender: validate::text("Gender", &self.gender, 15)?,
            contact: validate::contact(&self.contact)?,
            ..Default::default()
        })
    }
}

/// Each doctor has a private list in `<username>_patient.csv`.
pub struct PatientService {
    store: Store,
}

fn file_for(doctor: &str) -> String {
    format!("{doctor}_patient.csv")
}

fn id_number(id: &str) -> Option<u32> {
    id.strip_prefix('P')?.parse().ok()
}

impl PatientService {
    pub fn new(store: Store) -> Self {
        PatientService { store }
    }

    /// The next unused patient ID. Must be called while holding the lock.
    /// IDs are never reused, so a new patient cannot inherit old prescriptions.
    fn next_id(&self) -> Result<String> {
        let mut highest: u32 = self
            .store
            .read_text(COUNTER_FILE)?
            .trim()
            .parse()
            .unwrap_or(0);
        for entry in fs::read_dir(self.store.root())? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if name.ends_with("_patient.csv") {
                let patients: Vec<Patient> = self.store.load(&name)?;
                highest = patients
                    .iter()
                    .filter_map(|p| id_number(&p.id))
                    .fold(highest, u32::max);
            }
        }
        if let Ok(folders) = fs::read_dir(self.store.path("Patients")) {
            highest = folders
                .filter_map(|e| id_number(&e.ok()?.file_name().to_string_lossy()))
                .fold(highest, u32::max);
        }
        let next = highest + 1;
        self.store
            .write_atomic(COUNTER_FILE, next.to_string().as_bytes())?;
        Ok(format!("P{next:04}"))
    }

    /// Patients in file order. Rows from the C version get an ID the first time.
    pub fn list(&self, doctor: &str) -> Result<Vec<Patient>> {
        let file = file_for(doctor);
        let patients: Vec<Patient> = self.store.load(&file)?;
        if patients.iter().all(|p| !p.id.is_empty()) {
            return Ok(patients);
        }
        self.store.locked(|| {
            let mut patients: Vec<Patient> = self.store.load(&file)?;
            for i in 0..patients.len() {
                if patients[i].id.is_empty() {
                    patients[i].id = self.next_id()?;
                    // Save at once so that the next ID takes this one into account.
                    self.store.save(&file, &patients)?;
                }
            }
            Ok(patients)
        })
    }

    pub fn add(&self, doctor: &str, input: &PatientInput) -> Result<Patient> {
        let mut patient = input.validated()?;
        patient.registered = Local::now().format("%d/%m/%Y").to_string();
        self.list(doctor)?;
        self.store.locked(|| {
            let file = file_for(doctor);
            let mut patients: Vec<Patient> = self.store.load(&file)?;
            if patients
                .iter()
                .any(|p| p.contact == patient.contact && p.name.eq_ignore_ascii_case(&patient.name))
            {
                return Err(Error::invalid("This patient is already on your list."));
            }
            patient.id = self.next_id()?;
            patients.push(patient.clone());
            self.store.save(&file, &patients)?;
            Ok(patient)
        })
    }

    pub fn update(&self, doctor: &str, id: &str, input: &PatientInput) -> Result<()> {
        let changes = input.validated()?;
        self.store
            .update(&file_for(doctor), |patients: &mut Vec<Patient>| {
                let patient = patients
                    .iter_mut()
                    .find(|p| p.id == id)
                    .ok_or_else(|| Error::invalid("That patient no longer exists."))?;
                *patient = Patient {
                    id: patient.id.clone(),
                    registered: patient.registered.clone(),
                    ..changes
                };
                Ok(())
            })
    }

    pub fn remove(&self, doctor: &str, id: &str) -> Result<()> {
        self.store
            .update(&file_for(doctor), |patients: &mut Vec<Patient>| {
                patients.retain(|p| p.id != id);
                Ok(())
            })
    }
}
