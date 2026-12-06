//! Interactive login check.
//!
//! ```text
//! cargo run -p steam-auth --example login            # password login (or saved token)
//! cargo run -p steam-auth --example login -- --qr    # QR login with the mobile app
//! cargo run -p steam-auth --example login -- --forget
//! ```
//!
//! On success the refresh token is saved in the OS keyring, so the next run
//! logs straight in without asking for anything.

use std::io::{self, BufRead, Write};
use std::time::Duration;

use steam_auth::store::{self, SavedLogin};
use steam_auth::{AuthSession, CodeKind, Confirmation, Tokens};
use steam_net::{Connection, Event, cm};
use steam_proto::{CMsgClientLicenseList, EMsg};

type BoxError = Box<dyn std::error::Error + Send + Sync>;

#[tokio::main]
async fn main() -> Result<(), BoxError> {
    tracing_subscriber::fmt()
        .with_env_filter(std::env::var("RUST_LOG").unwrap_or_else(|_| "steam_net=info,steam_auth=info".into()))
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let use_qr = args.iter().any(|a| a == "--qr");

    if args.iter().any(|a| a == "--forget") {
        tokio::task::spawn_blocking(store::clear).await??;
        println!("Saved login removed from the keyring.");
        return Ok(());
    }

    let device = device_name();
    let http = reqwest::Client::new();
    let server = cm::fetch_servers(&http, 0).await?.remove(0);
    let (conn, mut events) = Connection::connect(&server).await?;

    let saved = tokio::task::spawn_blocking(store::load).await??;
    let login = match saved {
        Some(saved) if !use_qr => {
            println!("Found a saved login for {}, using it.", saved.account_name);
            saved
        }
        _ => {
            let tokens = interactive_login(&conn, &device, use_qr).await?;
            let login = SavedLogin::from(&tokens);
            let to_save = login.clone();
            tokio::task::spawn_blocking(move || store::save(&to_save)).await??;
            println!("Login saved to the keyring.");
            login
        }
    };

    match steam_auth::logon(&conn, &login.account_name, &login.refresh_token, &device).await {
        Ok(_) => println!("Logged on as {} (SteamID {}).", login.account_name, conn.steamid()),
        Err(err) => {
            println!("Logon failed: {err}");
            println!("If the saved token expired, run with --forget and log in again.");
            return Err(err.into());
        }
    }

    // Show what Steam pushes right after logon; the license list is what
    // step 5 turns into the game library.
    let deadline = tokio::time::sleep(Duration::from_secs(5));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline => break,
            event = events.recv() => match event {
                Some(Event::Packet(p)) if p.emsg == EMsg::ClientLicenseList => {
                    let list: CMsgClientLicenseList = p.decode_body()?;
                    println!("License list received: {} license(s).", list.licenses.len());
                }
                Some(Event::Packet(_)) => {}
                Some(Event::Disconnected) | None => {
                    println!("Disconnected.");
                    break;
                }
            },
        }
    }
    conn.disconnect();
    Ok(())
}

async fn interactive_login(conn: &Connection, device: &str, use_qr: bool) -> Result<Tokens, BoxError> {
    let mut session = if use_qr {
        let session = AuthSession::with_qr(conn, device).await?;
        print_qr(session.qr_url().unwrap_or_default())?;
        println!("Scan this with the Steam mobile app.");
        session
    } else {
        let account = prompt("Account name: ")?;
        let password = rpassword::prompt_password("Password: ")?;
        AuthSession::with_credentials(conn, &account, &password, device, None).await?
    };

    let confirmations = session.confirmations().to_vec();
    if let Some(kind) = confirmations.iter().find_map(|c| match c {
        Confirmation::DeviceCode => Some(CodeKind::Device),
        Confirmation::EmailCode { .. } => Some(CodeKind::Email),
        _ => None,
    }) {
        if confirmations.contains(&Confirmation::DeviceConfirmation) {
            println!("You can also approve this login in the Steam mobile app instead.");
        }
        let hint = match confirmations
            .iter()
            .find(|c| matches!(c, Confirmation::EmailCode { .. }))
        {
            Some(Confirmation::EmailCode { email_domain }) if kind == CodeKind::Email => {
                format!("Steam Guard code (sent to your @{email_domain} email): ")
            }
            _ => "Steam Guard code from the mobile app: ".to_owned(),
        };
        let code = prompt(&hint)?;
        session.submit_code(&code, kind).await?;
    } else if confirmations.contains(&Confirmation::DeviceConfirmation) {
        println!("Approve the login in the Steam mobile app…");
    } else if confirmations.contains(&Confirmation::EmailConfirmation) {
        println!("Click the confirmation link Steam emailed you…");
    }

    let mut last_qr = session.qr_url().map(str::to_owned);
    loop {
        if let Some(tokens) = session.poll().await? {
            println!("Login approved for {}.", tokens.account_name);
            return Ok(tokens);
        }
        if use_qr && session.qr_url().map(str::to_owned) != last_qr {
            last_qr = session.qr_url().map(str::to_owned);
            print_qr(last_qr.as_deref().unwrap_or_default())?;
            println!("The QR code changed; scan the new one.");
        }
        tokio::time::sleep(session.poll_interval()).await;
    }
}

fn prompt(text: &str) -> io::Result<String> {
    print!("{text}");
    io::stdout().flush()?;
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line)?;
    Ok(line.trim().to_owned())
}

fn print_qr(url: &str) -> Result<(), BoxError> {
    use qrcode::render::unicode;
    let code = qrcode::QrCode::new(url.as_bytes())?;
    let image = code.render::<unicode::Dense1x2>().quiet_zone(true).build();
    println!("{image}");
    Ok(())
}

fn device_name() -> String {
    std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|h| h.trim().to_owned())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "Rust Steam client".into())
}
