//! `ClientLogon` with a refresh token.

use steam_net::{Connection, PROTOCOL_VERSION, SteamId};
use steam_proto::{CMsgClientLogon, CMsgClientLogonResponse};

use crate::Result;
use crate::session::OS_TYPE;

/// Builds the logon message for a token login.
pub fn logon_message(account_name: &str, refresh_token: &str, machine_name: &str) -> CMsgClientLogon {
    CMsgClientLogon {
        protocol_version: Some(PROTOCOL_VERSION),
        account_name: Some(account_name.to_owned()),
        // Steam takes the refresh token in the field named `access_token`.
        access_token: Some(refresh_token.to_owned()),
        should_remember_password: Some(true),
        client_os_type: Some(OS_TYPE as u32),
        client_language: Some("english".into()),
        machine_name: Some(machine_name.to_owned()),
        chat_mode: Some(2), // new-style chat
        supports_rate_limit_response: Some(true),
        ..Default::default()
    }
}

/// Logs `conn` on as the account the refresh token belongs to.
pub async fn logon(
    conn: &Connection,
    account_name: &str,
    refresh_token: &str,
    machine_name: &str,
) -> Result<CMsgClientLogonResponse> {
    let message = logon_message(account_name, refresh_token, machine_name);
    Ok(conn.logon(SteamId::INDIVIDUAL_UNKNOWN, &message).await?)
}
