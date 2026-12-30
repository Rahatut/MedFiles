use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

use argon2::Argon2;
use argon2::password_hash::{PasswordHasher, PasswordVerifier};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};
use crate::model::{Role, Session, validate};
use crate::storage::Store;

const MAX_ATTEMPTS: u32 = 5;
const LOCKOUT: Duration = Duration::from_secs(30);

/// Accounts live in `<Role>_credentials.txt`, one `username,hash` per line.
///
/// New hashes use salted Argon2id. The unsalted SHA-256 hashes written by the C
/// version are still accepted and are upgraded on the next successful login.
pub struct AuthService {
    store: Store,
    failures: RefCell<HashMap<(Role, String), (u32, Instant)>>,
}

impl AuthService {
    pub fn new(store: Store) -> Self {
        AuthService {
            store,
            failures: RefCell::default(),
        }
    }

    fn accounts(&self, role: Role) -> Result<Vec<(String, String)>> {
        let text = self.store.read_text(role.credentials_file())?;
        Ok(text
            .lines()
            .filter_map(|line| line.trim().split_once(','))
            .map(|(user, hash)| (user.to_string(), hash.to_string()))
            .collect())
    }

    fn save(&self, role: Role, accounts: &[(String, String)]) -> Result<()> {
        let text: String = accounts
            .iter()
            .map(|(user, hash)| format!("{user},{hash}\n"))
            .collect();
        self.store
            .write_atomic(role.credentials_file(), text.as_bytes())
    }

    pub fn usernames(&self, role: Role) -> Result<Vec<String>> {
        Ok(self
            .accounts(role)?
            .into_iter()
            .map(|(user, _)| user)
            .collect())
    }

    /// True until the first administrator has been created.
    pub fn needs_setup(&self) -> Result<bool> {
        Ok(self.accounts(Role::Admin)?.is_empty())
    }

    pub fn login(&self, role: Role, username: &str, password: &str) -> Result<Session> {
        let key = (role, username.to_string());
        if let Some(&(count, last)) = self.failures.borrow().get(&key)
            && count >= MAX_ATTEMPTS
            && last.elapsed() < LOCKOUT
        {
            let wait = (LOCKOUT - last.elapsed()).as_secs() + 1;
            return Err(Error::invalid(format!(
                "Too many attempts. Wait {wait} seconds."
            )));
        }

        let matched = self
            .accounts(role)?
            .into_iter()
            .find(|(user, hash)| user == username && verify(password, hash));

        let Some((_, hash)) = matched else {
            let mut failures = self.failures.borrow_mut();
            let entry = failures.entry(key).or_insert((0, Instant::now()));
            *entry = (entry.0 + 1, Instant::now());
            return Err(Error::invalid("Incorrect username or password."));
        };

        self.failures.borrow_mut().remove(&key);
        if is_legacy(&hash) {
            self.set_password_unchecked(role, username, password)?;
        }
        Ok(Session {
            role,
            username: username.to_string(),
        })
    }

    /// Creates an account. User IDs are unique across all roles.
    pub fn create(&self, role: Role, username: &str, password: &str) -> Result<()> {
        let username = validate::username(username)?;
        validate::new_password(password)?;
        let hash = hash_password(password)?;
        self.store.locked(|| {
            for other in Role::ALL {
                if self
                    .usernames(other)?
                    .iter()
                    .any(|u| u.eq_ignore_ascii_case(&username))
                {
                    return Err(Error::invalid(format!(
                        "User ID '{username}' is already taken."
                    )));
                }
            }
            let mut accounts = self.accounts(role)?;
            accounts.push((username.clone(), hash));
            self.save(role, &accounts)
        })
    }

    pub fn change_password(&self, session: &Session, current: &str, new: &str) -> Result<()> {
        let known = self
            .accounts(session.role)?
            .iter()
            .any(|(user, hash)| *user == session.username && verify(current, hash));
        if !known {
            return Err(Error::invalid("The current password is wrong."));
        }
        self.reset_password(session.role, &session.username, new)
    }

    /// Used by an administrator, who does not need the old password.
    pub fn reset_password(&self, role: Role, username: &str, new: &str) -> Result<()> {
        validate::new_password(new)?;
        self.set_password_unchecked(role, username, new)
    }

    /// Stores a new hash without applying the length rule (for upgrades).
    fn set_password_unchecked(&self, role: Role, username: &str, password: &str) -> Result<()> {
        let hash = hash_password(password)?;
        self.store.locked(|| {
            let mut accounts = self.accounts(role)?;
            // Old files may list a user twice; keep a single line.
            let position = accounts
                .iter()
                .position(|(user, _)| user == username)
                .ok_or_else(|| Error::invalid("That account no longer exists."))?;
            accounts.retain(|(user, _)| user != username);
            accounts.insert(position.min(accounts.len()), (username.to_string(), hash));
            self.save(role, &accounts)
        })
    }

    pub fn remove(&self, role: Role, username: &str) -> Result<()> {
        self.store.locked(|| {
            let mut accounts = self.accounts(role)?;
            accounts.retain(|(user, _)| user != username);
            self.save(role, &accounts)
        })
    }
}

fn hash_password(password: &str) -> Result<String> {
    Argon2::default()
        .hash_password(password.as_bytes())
        .map(|hash| hash.to_string())
        .map_err(|error| Error::invalid(format!("Could not hash the password: {error}")))
}

fn is_legacy(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit())
}

fn verify(password: &str, stored: &str) -> bool {
    if is_legacy(stored) {
        let digest: String = Sha256::digest(password.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        digest.eq_ignore_ascii_case(stored)
    } else {
        Argon2::default()
            .verify_password(password.as_bytes(), stored)
            .is_ok()
    }
}
