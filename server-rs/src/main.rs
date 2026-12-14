mod agent_provider;
mod agents;
mod app;
mod attachments;
mod auto_labels;
mod calendar;
mod compose_markup;
mod contacts;
mod drafts;
mod events;
mod google_calendar;
mod http;
mod ical;
mod history_import;
mod imap_folders;
mod invitations;
mod logos;
mod mail_actions;
mod mail_summary;
mod mcp;
mod message_content;
mod messages;
mod native_privacy;
mod native_reader;
mod notification_policy;
mod offers;
mod outbox;
mod provider_search;
mod providers;
mod reply_reminders;
mod routes;
mod rules;
mod saved_views;
mod search;
mod sorting;
mod store;
mod unsubscribe;
mod wire_json;
mod workspace;
mod workspace_backup;
mod workspace_edits;

use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{IpAddr, Ipv4Addr},
    sync::{
        Arc, RwLock,
        atomic::{AtomicBool, Ordering},
    },
};

use anyhow::{Context, Result};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let port = std::env::var("SERVER_PORT")
        .unwrap_or_else(|_| "32145".into())
        .parse::<u16>()
        .context("Invalid SERVER_PORT")?;
    let settings = app::Settings::from_env(port)?;
    let desktop_token = settings.desktop_token_handle();
    let store = store::Store::from_env()?;
    store.hold_outbox(true)?;
    let tray_mode = std::env::var("MAIL_DESKTOP_TRAY").as_deref() == Ok("1");
    let sidecar_mode = std::env::var("MAIL_DESKTOP_SIDECAR").as_deref() == Ok("1");
    let desktop_online = (!tray_mode && sidecar_mode).then(|| Arc::new(AtomicBool::new(false)));
    let drain_on_exit = std::env::var("MAIL_DESKTOP_DRAIN_ON_EXIT").as_deref() == Ok("1");
    let (app, store, dispatch) = app::configure(settings, store, port, desktop_online.clone());
    let bind_addr = parse_bind_addr(&std::env::var("EMC2_BIND_ADDR").unwrap_or_default())?;
    let service = app.serve(std::net::SocketAddr::from((bind_addr, port)));
    if tray_mode {
        let (parent_closed, closed) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            read_tray_commands(
                std::io::stdin().lock(),
                std::io::stdout().lock(),
                &desktop_token,
            );
            let _ = parent_closed.send(());
        });
        tokio::select! {
            result = service => result?,
            _ = closed => {
                dispatch.shutdown_drain(store).await;
                std::process::exit(0);
            }
        }
    } else if let Some(online) = desktop_online {
        let (parent_closed, closed) = tokio::sync::oneshot::channel();
        std::thread::spawn(move || {
            read_parent_online(std::io::stdin().lock(), &online);
            let _ = parent_closed.send(());
        });
        tokio::select! {
            result = service => result?,
            _ = closed => {
                if drain_on_exit {
                    dispatch.shutdown_drain(store).await;
                }
                std::process::exit(0);
            }
        }
    } else {
        service.await?;
    }
    Ok(())
}

fn parse_bind_addr(value: &str) -> Result<IpAddr> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(IpAddr::V4(Ipv4Addr::LOCALHOST));
    }
    value.parse().context("Invalid EMC2_BIND_ADDR")
}

fn read_parent_online(input: impl Read, online: &AtomicBool) {
    for byte in BufReader::new(input).bytes().map_while(|byte| byte.ok()) {
        match byte {
            b'0' => online.store(false, Ordering::SeqCst),
            b'1' => online.store(true, Ordering::SeqCst),
            _ => (),
        }
    }
}

fn valid_tray_token(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn read_tray_commands(input: impl BufRead, mut output: impl Write, desktop_token: &RwLock<String>) {
    for line in input.lines().map_while(|line| line.ok()) {
        let trimmed = line.trim_end_matches('\r');
        if let Some(token) = trimmed.strip_prefix("SESSION ") {
            if valid_tray_token(token) {
                *desktop_token
                    .write()
                    .unwrap_or_else(|poisoned| poisoned.into_inner()) = token.to_owned();
                let _ = writeln!(output, "PROFILE_SESSION");
                let _ = output.flush();
            }
        } else if let Some(token) = trimmed.strip_prefix("REVOKE ")
            && valid_tray_token(token)
        {
            *desktop_token
                .write()
                .unwrap_or_else(|poisoned| poisoned.into_inner()) = token.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bind_addr_defaults_to_loopback_and_accepts_wildcard() {
        assert_eq!(
            parse_bind_addr("").unwrap(),
            IpAddr::V4(Ipv4Addr::LOCALHOST)
        );
        assert_eq!(
            parse_bind_addr(" 0.0.0.0 ").unwrap(),
            IpAddr::V4(Ipv4Addr::UNSPECIFIED)
        );
        assert!(parse_bind_addr("not-an-ip").is_err());
    }

    #[test]
    fn parent_pipe_applies_electrons_online_state() {
        let online = AtomicBool::new(false);
        read_parent_online(&b"1"[..], &online);
        assert!(online.load(Ordering::SeqCst));
        read_parent_online(&b"0"[..], &online);
        assert!(!online.load(Ordering::SeqCst));
    }

    #[test]
    fn tray_pipe_rotates_and_revokes_valid_session_tokens() {
        let initial = "0".repeat(64);
        let session = "a".repeat(64);
        let revoked = "b".repeat(64);
        let token = RwLock::new(initial.clone());
        let input = format!("SESSION invalid\nSESSION {session}\nREVOKE {revoked}\n");
        let mut output = Vec::new();
        read_tray_commands(input.as_bytes(), &mut output, &token);
        assert_eq!(String::from_utf8(output).unwrap(), "PROFILE_SESSION\n");
        assert_eq!(*token.read().unwrap(), revoked);
    }
}
