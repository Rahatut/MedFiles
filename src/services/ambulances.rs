use crate::error::{Error, Result};
use crate::model::{Ambulance, AmbulanceStatus, validate};
use crate::storage::Store;

const FILE: &str = "ambulance_services.csv";

pub struct AmbulanceService {
    store: Store,
}

fn find<'a>(all: &'a mut [Ambulance], number: &str) -> Result<&'a mut Ambulance> {
    all.iter_mut()
        .find(|a| a.number == number)
        .ok_or_else(|| Error::invalid(format!("Ambulance {number} no longer exists.")))
}

impl AmbulanceService {
    pub fn new(store: Store) -> Self {
        AmbulanceService { store }
    }

    pub fn list(&self) -> Result<Vec<Ambulance>> {
        self.store.load(FILE)
    }

    pub fn add(&self, number: &str, contact: &str) -> Result<()> {
        let ambulance = Ambulance {
            number: validate::text("Ambulance number", number, 30)?,
            contact: validate::contact(contact)?,
            status: AmbulanceStatus::Unbooked,
        };
        self.store.update(FILE, |all: &mut Vec<Ambulance>| {
            if all
                .iter()
                .any(|a| a.number.eq_ignore_ascii_case(&ambulance.number))
            {
                return Err(Error::invalid(
                    "An ambulance with that number already exists.",
                ));
            }
            all.push(ambulance);
            Ok(())
        })
    }

    pub fn set_contact(&self, number: &str, contact: &str) -> Result<()> {
        let contact = validate::contact(contact)?;
        self.store.update(FILE, |all: &mut Vec<Ambulance>| {
            find(all, number)?.contact = contact;
            Ok(())
        })
    }

    pub fn remove(&self, number: &str) -> Result<()> {
        self.store.update(FILE, |all: &mut Vec<Ambulance>| {
            if find(all, number)?.status == AmbulanceStatus::Booked {
                return Err(Error::invalid("A booked ambulance cannot be deleted."));
            }
            all.retain(|a| a.number != number);
            Ok(())
        })
    }

    /// Books or releases an ambulance. Fails if it is already in that state.
    pub fn set_status(&self, number: &str, status: AmbulanceStatus) -> Result<()> {
        self.store.update(FILE, |all: &mut Vec<Ambulance>| {
            let ambulance = find(all, number)?;
            if ambulance.status == status {
                return Err(Error::invalid(format!(
                    "Ambulance {number} is already {}.",
                    status.as_str().to_lowercase()
                )));
            }
            ambulance.status = status;
            Ok(())
        })
    }
}
