use std::io;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("WebSocket error: {0}")]
    WebSocket(#[from] tokio_tungstenite::tungstenite::Error),
    #[error("malformed packet: {0}")]
    Malformed(&'static str),
    #[error("protobuf decode error: {0}")]
    Decode(#[from] prost::DecodeError),
    #[error("decompression failed: {0}")]
    Decompress(#[from] io::Error),
    #[error("no CM servers available")]
    NoServers,
    #[error("connection closed")]
    Closed,
    #[error("timed out waiting for a response")]
    Timeout,
    /// Steam answered with a non-OK `EResult`.
    #[error(
        "Steam returned {} ({eresult}){}",
        crate::eresult::name(*eresult).unwrap_or("EResult"),
        message.as_deref().map(|m| format!(": {m}")).unwrap_or_default()
    )]
    EResult { eresult: i32, message: Option<String> },
}
