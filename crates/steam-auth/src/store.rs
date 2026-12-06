//! Keeps the last login in the OS keyring (Secret Service on Linux,
//! Keychain on macOS, Credential Manager on Windows).
//!
//! These calls block on the keyring service: from async code, run them in
//! `tokio::task::spawn_blocking`.

use serde::{Deserialize, Serialize};

use crate::{Result, Tokens};

const SERVICE: &str = "rusty-vapor";
const USER: &str = "last-login";
/// Service name from before the project was renamed. [`load`] moves a login
/// saved under it to [`SERVICE`]; [`clear`] removes it too.
const OLD_SERVICE: &str = "amazing-steam";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedLogin {
    pub account_name: String,
    pub refresh_token: String,
    #[serde(default)]
    pub guard_data: Option<String>,
}

impl From<&Tokens> for SavedLogin {
    fn from(t: &Tokens) -> Self {
        SavedLogin {
            account_name: t.account_name.clone(),
            refresh_token: t.refresh_token.clone(),
            guard_data: t.guard_data.clone(),
        }
    }
}

fn entry() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(SERVICE, USER)?)
}

fn old_entry() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(OLD_SERVICE, USER)?)
}

pub fn save(login: &SavedLogin) -> Result<()> {
    entry()?.set_password(&serde_json::to_string(login)?)?;
    Ok(())
}

/// The saved login, or `None` if there is none.
pub fn load() -> Result<Option<SavedLogin>> {
    match entry()?.get_password() {
        Ok(json) => Ok(Some(serde_json::from_str(&json)?)),
        Err(keyring::Error::NoEntry) => migrate_old(),
        Err(e) => Err(e.into()),
    }
}

/// Moves a login saved under [`OLD_SERVICE`] to [`SERVICE`]. The old entry is
/// only deleted once the new one is written, so a failure loses nothing.
fn migrate_old() -> Result<Option<SavedLogin>> {
    let old = old_entry()?;
    let json = match old.get_password() {
        Ok(json) => json,
        Err(keyring::Error::NoEntry) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let login: SavedLogin = serde_json::from_str(&json)?;
    if save(&login).is_ok() {
        let _ = old.delete_credential();
    }
    Ok(Some(login))
}

/// Forgets the saved login (log out), including one under the old name.
pub fn clear() -> Result<()> {
    for entry in [entry()?, old_entry()?] {
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => {}
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
