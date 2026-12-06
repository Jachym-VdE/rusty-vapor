//! Keeps the last login in the OS keyring (Secret Service on Linux,
//! Keychain on macOS, Credential Manager on Windows).
//!
//! These calls block on the keyring service: from async code, run them in
//! `tokio::task::spawn_blocking`.

use serde::{Deserialize, Serialize};

use crate::{Result, Tokens};

const SERVICE: &str = "amazing-steam";
const USER: &str = "last-login";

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

pub fn save(login: &SavedLogin) -> Result<()> {
    entry()?.set_password(&serde_json::to_string(login)?)?;
    Ok(())
}

/// The saved login, or `None` if there is none.
pub fn load() -> Result<Option<SavedLogin>> {
    match entry()?.get_password() {
        Ok(json) => Ok(Some(serde_json::from_str(&json)?)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Forgets the saved login (log out).
pub fn clear() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
