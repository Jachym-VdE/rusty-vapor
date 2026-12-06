pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Net(#[from] steam_net::Error),
    #[error("Steam sent an unusable RSA key: {0}")]
    BadKey(String),
    #[error("password encryption failed: {0}")]
    Encrypt(String),
    #[error("this login needs a {0:?} code, which the session did not offer")]
    CodeNotOffered(crate::CodeKind),
    #[error("keyring error: {0}")]
    Keyring(#[from] keyring::Error),
    #[error("saved login is corrupt: {0}")]
    Corrupt(#[from] serde_json::Error),
}
