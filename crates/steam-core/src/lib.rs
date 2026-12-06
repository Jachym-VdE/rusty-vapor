//! Session logic shared by the UI: login state machine, library loading.
//!
//! The UI talks to a background [`client`] task: it sends [`Command`]s and
//! receives [`Update`]s. Nothing here depends on the UI toolkit.

pub mod client;
pub mod library;
pub mod vdf;

pub use client::{Command, CommandSender, Update, spawn};
pub use library::{AppKind, OwnedApp};
