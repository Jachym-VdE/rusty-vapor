//! Tests against the real Steam network. They need internet access and are
//! ignored by default: `cargo test -p steam-net -- --ignored --nocapture`.

use std::time::Duration;

use steam_net::{Connection, Event, PROTOCOL_VERSION, SteamId, cm};
use steam_proto::{
    CAuthenticationGetPasswordRsaPublicKeyRequest, CAuthenticationGetPasswordRsaPublicKeyResponse, CMsgClientLogon,
};

fn init_logs() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "steam_net=debug".into()))
        .with_test_writer()
        .try_init();
}

async fn connect() -> (Connection, tokio::sync::mpsc::UnboundedReceiver<Event>) {
    let http = reqwest::Client::new();
    let servers = cm::fetch_servers(&http, 0).await.expect("CM list");
    for server in servers.iter().take(3) {
        match Connection::connect(server).await {
            Ok(pair) => return pair,
            Err(err) => eprintln!("{} failed: {err}", server.endpoint),
        }
    }
    panic!("could not connect to any CM");
}

#[tokio::test]
#[ignore = "talks to the live Steam network"]
async fn anonymous_logon_stays_connected() {
    init_logs();
    let (conn, mut events) = connect().await;

    let logon = CMsgClientLogon {
        protocol_version: Some(PROTOCOL_VERSION),
        client_language: Some("english".into()),
        ..Default::default()
    };
    let response = conn.logon(SteamId::ANONYMOUS, &logon).await.expect("anonymous logon");
    assert_eq!(response.eresult(), 1);
    assert_ne!(
        conn.steamid().0,
        SteamId::ANONYMOUS.0,
        "Steam should assign an account id"
    );

    // Stay on long enough for at least two heartbeats. The CM drops clients
    // that stop sending them.
    let heartbeat = response.heartbeat_seconds().max(9) as u64;
    let deadline = tokio::time::sleep(Duration::from_secs(heartbeat * 2 + 3));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            event = events.recv() => match event {
                Some(Event::Packet(p)) => eprintln!("event: {:?}", p.emsg),
                Some(Event::Disconnected) | None => panic!("disconnected before the heartbeat window ended"),
            },
        }
    }
    conn.disconnect();
}

#[tokio::test]
#[ignore = "talks to the live Steam network"]
async fn unauthenticated_service_call() {
    init_logs();
    let (conn, _events) = connect().await;

    let response: CAuthenticationGetPasswordRsaPublicKeyResponse = conn
        .call_service(
            "Authentication.GetPasswordRSAPublicKey#1",
            &CAuthenticationGetPasswordRsaPublicKeyRequest {
                account_name: Some("rust_client_probe".into()),
            },
        )
        .await
        .expect("service call");
    assert!(!response.publickey_mod().is_empty(), "expected an RSA modulus");
    assert!(response.timestamp() > 0);
    conn.disconnect();
}
