//! Live check of the login service, without any account:
//! `cargo test -p steam-auth -- --ignored`.

use steam_auth::AuthSession;
use steam_net::{Connection, cm};

#[tokio::test]
#[ignore = "talks to the live Steam network"]
async fn qr_session_starts_and_polls() {
    let http = reqwest::Client::new();
    let server = cm::fetch_servers(&http, 0).await.unwrap().remove(0);
    let (conn, _events) = Connection::connect(&server).await.unwrap();

    let mut session = AuthSession::with_qr(&conn, "steam-auth test")
        .await
        .expect("QR session");
    let url = session.qr_url().expect("QR URL").to_owned();
    assert!(url.starts_with("https://s.team/"), "unexpected QR URL: {url}");

    // Nobody scans it, so Steam must report the login as still pending.
    assert!(session.poll().await.expect("poll").is_none());
    conn.disconnect();
}
