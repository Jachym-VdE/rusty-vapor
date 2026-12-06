//! Turns the account's licenses into a list of owned apps with names.
//!
//! licenses → package info (binary VDF, lists app ids)
//!          → app access tokens → app info (text VDF, has name and type).

use std::collections::BTreeSet;

use steam_net::{Connection, Packet};
use steam_proto::c_msg_client_license_list::License;
use steam_proto::c_msg_client_pics_product_info_request::{AppInfo, PackageInfo};
use steam_proto::{
    CMsgClientPicsAccessTokenRequest, CMsgClientPicsAccessTokenResponse, CMsgClientPicsProductInfoRequest,
    CMsgClientPicsProductInfoResponse, EMsg,
};

use crate::vdf::{self, Vdf};

/// Apps per product-info request, to keep each reply a reasonable size.
const APP_BATCH: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AppKind {
    Game,
    Application,
    Tool,
    Demo,
    Dlc,
    Other,
}

impl AppKind {
    fn parse(kind: &str) -> Self {
        match kind.to_ascii_lowercase().as_str() {
            "game" => AppKind::Game,
            "application" => AppKind::Application,
            "tool" => AppKind::Tool,
            "demo" => AppKind::Demo,
            "dlc" => AppKind::Dlc,
            _ => AppKind::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnedApp {
    pub appid: u32,
    pub name: String,
    pub kind: AppKind,
}

/// Loads every app the licenses grant, sorted by name.
pub async fn load(conn: &Connection, licenses: &[License]) -> steam_net::Result<Vec<OwnedApp>> {
    let packages: Vec<PackageInfo> = licenses
        .iter()
        .map(|l| PackageInfo {
            packageid: l.package_id,
            access_token: l.access_token,
        })
        .collect();
    let package_replies = product_info(
        conn,
        CMsgClientPicsProductInfoRequest {
            packages,
            ..Default::default()
        },
    )
    .await?;

    let mut appids = BTreeSet::new();
    for reply in &package_replies {
        for package in &reply.packages {
            appids.extend(apps_in_package(package.buffer()));
        }
    }
    tracing::info!(packages = licenses.len(), apps = appids.len(), "resolved licenses");
    let appids: Vec<u32> = appids.into_iter().collect();

    let mut apps = Vec::with_capacity(appids.len());
    let mut missing = 0usize;
    for batch in appids.chunks(APP_BATCH) {
        let tokens: CMsgClientPicsAccessTokenResponse = conn
            .call(
                EMsg::ClientPICSAccessTokenRequest,
                &CMsgClientPicsAccessTokenRequest {
                    appids: batch.to_vec(),
                    ..Default::default()
                },
            )
            .await?
            .decode_body()?;
        let token_for = |appid: u32| {
            tokens
                .app_access_tokens
                .iter()
                .find(|t| t.appid() == appid)
                .and_then(|t| t.access_token)
        };
        let request = CMsgClientPicsProductInfoRequest {
            apps: batch
                .iter()
                .map(|&appid| AppInfo {
                    appid: Some(appid),
                    access_token: token_for(appid),
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        };
        for reply in product_info(conn, request).await? {
            for app in &reply.apps {
                match parse_app(app.appid(), app.buffer()) {
                    Some(owned) => apps.push(owned),
                    // Large entries can be served over HTTP instead; not supported yet.
                    None => missing += 1,
                }
            }
        }
    }
    if missing > 0 {
        tracing::warn!(missing, "apps without usable info");
    }

    apps.sort_by_cached_key(|a| a.name.to_lowercase());
    Ok(apps)
}

async fn product_info(
    conn: &Connection,
    request: CMsgClientPicsProductInfoRequest,
) -> steam_net::Result<Vec<CMsgClientPicsProductInfoResponse>> {
    let is_last = |p: &Packet| {
        !p.decode_body::<CMsgClientPicsProductInfoResponse>()
            .map(|r| r.response_pending())
            .unwrap_or(false)
    };
    conn.call_many(EMsg::ClientPICSProductInfoRequest, &request, is_last)
        .await?
        .iter()
        .map(Packet::decode_body)
        .collect()
}

/// App ids listed in a package-info buffer: a 4-byte prefix, then binary VDF.
fn apps_in_package(buffer: &[u8]) -> Vec<u32> {
    let Some(kv) = buffer.get(4..) else { return Vec::new() };
    match vdf::parse_binary(kv) {
        Ok((_, root)) => root
            .get("appids")
            .map(|ids| {
                ids.entries()
                    .iter()
                    .filter_map(|(_, v)| v.as_i64())
                    .map(|id| id as u32)
                    .collect()
            })
            .unwrap_or_default(),
        Err(err) => {
            tracing::warn!(%err, "bad package info");
            Vec::new()
        }
    }
}

/// Reads name and type from an app-info buffer (text VDF ending in a NUL).
fn parse_app(appid: u32, buffer: &[u8]) -> Option<OwnedApp> {
    if buffer.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(buffer);
    let (_, root) = vdf::parse_text(&text)
        .inspect_err(|err| tracing::warn!(appid, %err, "bad app info"))
        .ok()?;
    let common = root.get("common");
    let name = common
        .and_then(|c| c.get("name"))
        .and_then(Vdf::as_str)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("App {appid}"));
    let kind = common
        .and_then(|c| c.get("type"))
        .and_then(Vdf::as_str)
        .map(AppKind::parse)
        .unwrap_or(AppKind::Other);
    Some(OwnedApp { appid, name, kind })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_info_text() {
        let buf = b"\"appinfo\"\n{\n\"appid\" \"10\"\n\"common\"\n{\n\"name\" \"Example\"\n\"type\" \"game\"\n}\n}\n\0";
        let app = parse_app(10, buf).unwrap();
        assert_eq!(
            app,
            OwnedApp {
                appid: 10,
                name: "Example".into(),
                kind: AppKind::Game
            }
        );
        assert_eq!(parse_app(10, b""), None);
    }

    #[test]
    fn app_without_common_section() {
        let app = parse_app(7, b"\"appinfo\" { \"appid\" \"7\" }").unwrap();
        assert_eq!(app.name, "App 7");
        assert_eq!(app.kind, AppKind::Other);
    }

    #[test]
    fn package_buffer_skips_prefix() {
        // prefix + "0" { "appids" { "0" int 5 } }
        let mut b = vec![1, 0, 0, 0, 0x00, b'0', 0, 0x00];
        b.extend_from_slice(b"appids\0");
        b.extend_from_slice(&[0x02, b'0', 0]);
        b.extend_from_slice(&5i32.to_le_bytes());
        b.extend_from_slice(&[0x08, 0x08, 0x08]);
        assert_eq!(apps_in_package(&b), [5]);
        assert!(apps_in_package(&[1, 2]).is_empty());
    }
}
