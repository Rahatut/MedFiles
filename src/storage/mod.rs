//! All file access. Data stays in the same CSV and text files as the C version.
//!
//! Changes are made under a lock, so two running copies cannot overwrite each
//! other, and files are replaced atomically, so a crash cannot truncate them.

mod record;

pub use record::Record;

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::error::Result;

#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// Opens the data folder, creating it if needed.
    pub fn open(root: impl Into<PathBuf>) -> Result<Self> {
        let root = root.into();
        fs::create_dir_all(&root)?;
        Ok(Store { root })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    /// Runs `work` while holding the data folder lock.
    pub fn locked<T>(&self, work: impl FnOnce() -> Result<T>) -> Result<T> {
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.path(".lock"))?;
        lock.lock()?;
        work() // the lock is released when the file is closed
    }

    /// The whole file, or an empty string if it does not exist.
    pub fn read_text(&self, name: &str) -> Result<String> {
        match fs::read(self.path(name)) {
            Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn write_atomic(&self, name: &str, contents: &[u8]) -> Result<()> {
        let target = self.path(name);
        let temporary = self.path(&format!("{name}.tmp"));
        let mut file = File::create(&temporary)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temporary, &target)?;
        Ok(())
    }

    pub fn append_text(&self, name: &str, text: &str) -> Result<()> {
        let mut file = File::options()
            .create(true)
            .append(true)
            .open(self.path(name))?;
        file.write_all(text.as_bytes())?;
        Ok(())
    }

    /// Reads every row of a CSV file.
    pub fn load<R: Record>(&self, name: &str) -> Result<Vec<R>> {
        record::parse(&self.read_text(name)?)
    }

    pub fn save<R: Record>(&self, name: &str, records: &[R]) -> Result<()> {
        self.write_atomic(name, &record::render(records)?)
    }

    /// Loads, changes and saves a file as one locked step. Nothing is written
    /// if `change` returns an error.
    pub fn update<R: Record, T>(
        &self,
        name: &str,
        change: impl FnOnce(&mut Vec<R>) -> Result<T>,
    ) -> Result<T> {
        self.locked(|| {
            let mut records = self.load(name)?;
            let result = change(&mut records)?;
            self.save(name, &records)?;
            Ok(result)
        })
    }
}
