//! Connection layer for the Steam CM (connection manager) network.
//!
//! - [`cm`] finds CM servers through the Steam Web API.
//! - [`packet`] encodes and decodes protobuf-framed CM packets.
//! - [`Connection`] owns one WebSocket to a CM: request/response matching,
//!   unsolicited events, logon session state and heartbeats.

pub mod cm;
mod connection;
pub mod eresult;
mod error;
pub mod packet;
pub mod steamid;

pub use connection::{Connection, Event, PROTOCOL_VERSION};
pub use error::{Error, Result};
pub use packet::Packet;
pub use steamid::SteamId;
