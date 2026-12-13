use serde::Serialize;

/// A mailbox the Accounts settings can connect with an email and password.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImapProvider {
    pub id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub action: &'static str,
    pub servers: Option<ImapServers>,
    pub help_url: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ImapServers {
    pub imap_host: &'static str,
    pub imap_port: u16,
    pub smtp_host: &'static str,
    pub smtp_port: u16,
}

pub const CUSTOM_IMAP: &str = "imap";

/// Same presets as the mail service, which fixes these servers for each provider.
pub const IMAP_PROVIDERS: [ImapProvider; 5] = [
    ImapProvider {
        id: "gmail-imap",
        name: "Gmail / Workspace",
        detail: "Email and app password",
        action: "Use app password",
        servers: Some(ImapServers {
            imap_host: "imap.gmail.com",
            imap_port: 993,
            smtp_host: "smtp.gmail.com",
            smtp_port: 465,
        }),
        help_url: Some("https://support.google.com/accounts/answer/185833"),
    },
    ImapProvider {
        id: "icloud",
        name: "iCloud Mail",
        detail: "Email and app password",
        action: "Connect",
        servers: Some(ImapServers {
            imap_host: "imap.mail.me.com",
            imap_port: 993,
            smtp_host: "smtp.mail.me.com",
            smtp_port: 587,
        }),
        help_url: Some("https://support.apple.com/102654"),
    },
    ImapProvider {
        id: "fastmail",
        name: "Fastmail",
        detail: "Email and app password",
        action: "Connect",
        servers: Some(ImapServers {
            imap_host: "imap.fastmail.com",
            imap_port: 993,
            smtp_host: "smtp.fastmail.com",
            smtp_port: 465,
        }),
        help_url: Some("https://www.fastmail.help/hc/en-us/articles/360058752854-App-passwords"),
    },
    ImapProvider {
        id: "yahoo",
        name: "Yahoo Mail",
        detail: "Email and app password",
        action: "Connect",
        servers: Some(ImapServers {
            imap_host: "imap.mail.yahoo.com",
            imap_port: 993,
            smtp_host: "smtp.mail.yahoo.com",
            smtp_port: 465,
        }),
        help_url: Some("https://help.yahoo.com/kb/SLN15241.html"),
    },
    ImapProvider {
        id: CUSTOM_IMAP,
        name: "Custom IMAP",
        detail: "TLS IMAP and SMTP",
        action: "Enter server settings",
        servers: None,
        help_url: None,
    },
];

pub fn imap_provider(id: &str) -> Option<&'static ImapProvider> {
    IMAP_PROVIDERS.iter().find(|provider| provider.id == id)
}

/// Display name for a connected account's provider.
pub fn provider_name(provider: &str) -> &'static str {
    match provider {
        "gmail" | "gmail-imap" => "Gmail",
        "microsoft" => "Outlook / Microsoft 365",
        other => imap_provider(other).map_or("IMAP", |provider| provider.name),
    }
}

/// Fixed product text only: provider errors stay out of account status.
pub fn account_status(sync_status: Option<&str>, needs_attention: bool) -> &'static str {
    match sync_status {
        Some("queued") => "Connection retry queued.",
        Some("running") => "Mail sync running.",
        _ if needs_attention => "Connection needs attention. Retry connection.",
        _ => "Connected. Cached mail may be incomplete.",
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImapSetup<'a> {
    provider: &'static str,
    email: &'a str,
    password: &'a str,
    #[serde(flatten)]
    servers: Option<CustomServers<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CustomServers<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<&'a str>,
    imap_host: &'a str,
    imap_port: u16,
    smtp_host: &'a str,
    smtp_port: u16,
}

/// Fields are email, password, username, IMAP host, IMAP port, SMTP host, SMTP port.
/// Presets send only the email and password; the service supplies their servers.
pub fn imap_setup<'a>(
    provider: &'static str,
    fields: &'a [String; 7],
) -> Result<ImapSetup<'a>, &'static str> {
    let [email, password, username, imap, imap_port, smtp, smtp_port] = fields;
    let Some(preset) = imap_provider(provider) else {
        return Err("Choose an email provider.");
    };
    if preset.servers.is_some() {
        if !email.trim().contains('@') || password.is_empty() {
            return Err("Enter an email address and app password.");
        }
        if provider == "gmail-imap" {
            let letters = password.chars().filter(|c| *c != ' ');
            if letters.clone().count() != 16 || !letters.into_iter().all(|c| c.is_ascii_lowercase())
            {
                return Err(
                    "Enter the 16-letter Google app password. Do not use your regular Google password.",
                );
            }
        }
        return Ok(ImapSetup {
            provider: preset.id,
            email: email.trim(),
            password,
            servers: None,
        });
    }
    let imap_port = imap_port
        .trim()
        .parse::<u16>()
        .ok()
        .filter(|port| *port != 0)
        .ok_or("Enter an IMAP port from 1 to 65535.")?;
    let smtp_port = match smtp_port.trim() {
        "465" => 465,
        "587" => 587,
        _ => return Err("Use SMTP port 465 or 587."),
    };
    if !email.trim().contains('@')
        || password.is_empty()
        || imap.trim().is_empty()
        || smtp.trim().is_empty()
    {
        return Err("Enter an email address, password, and both server names.");
    }
    Ok(ImapSetup {
        provider: preset.id,
        email: email.trim(),
        password,
        servers: Some(CustomServers {
            username: (!username.trim().is_empty()).then_some(username.trim()),
            imap_host: imap.trim(),
            imap_port,
            smtp_host: smtp.trim(),
            smtp_port,
        }),
    })
}

/// The next history import action for a folder and its button label.
pub fn history_action(status: &str) -> (&'static str, &'static str) {
    match status {
        "running" => ("stop", "Stop"),
        "stopped" | "failed" => ("resume", "Resume"),
        "complete" => ("start", "Start again"),
        "unavailable" => ("start", "Retry"),
        _ => ("start", "Start"),
    }
}

pub fn history_status(status: &str, skipped_oversized: u64) -> &'static str {
    match status {
        "running" => "Importing",
        "stopped" => "Stopped",
        "complete" if skipped_oversized > 0 => "Complete with omissions",
        "complete" => "Complete",
        "unavailable" => "Unavailable",
        "failed" => "Import paused",
        _ => "Not started",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(values: [&str; 7]) -> [String; 7] {
        values.map(str::to_owned)
    }

    #[test]
    fn custom_imap_setup_preserves_password_and_validates_ports() {
        let mut fields = fields([
            " demo@example.test ",
            " pass ",
            "",
            "imap.example.test",
            "993",
            "smtp.example.test",
            "587",
        ]);
        let input = serde_json::to_value(imap_setup(CUSTOM_IMAP, &fields).unwrap()).unwrap();
        assert_eq!(input["provider"], "imap");
        assert_eq!(input["password"], " pass ");
        assert_eq!(input["email"], "demo@example.test");
        assert_eq!(input["imapHost"], "imap.example.test");
        assert_eq!(input["smtpPort"], 587);
        assert!(input.get("username").is_none());
        fields[2] = " demo ".into();
        let input = serde_json::to_value(imap_setup(CUSTOM_IMAP, &fields).unwrap()).unwrap();
        assert_eq!(input["username"], "demo");
        fields[6] = "25".into();
        assert!(imap_setup(CUSTOM_IMAP, &fields).is_err());
    }

    #[test]
    fn provider_presets_match_the_mail_service_and_send_only_credentials() {
        let ids: Vec<_> = IMAP_PROVIDERS.iter().map(|provider| provider.id).collect();
        assert_eq!(ids, ["gmail-imap", "icloud", "fastmail", "yahoo", "imap"]);
        let servers = |id| imap_provider(id).unwrap().servers.unwrap();
        assert_eq!(
            servers("gmail-imap"),
            ImapServers {
                imap_host: "imap.gmail.com",
                imap_port: 993,
                smtp_host: "smtp.gmail.com",
                smtp_port: 465
            }
        );
        assert_eq!(servers("icloud").smtp_host, "smtp.mail.me.com");
        assert_eq!(servers("icloud").smtp_port, 587);
        assert_eq!(servers("fastmail").imap_host, "imap.fastmail.com");
        assert_eq!(servers("yahoo").smtp_host, "smtp.mail.yahoo.com");
        assert!(imap_provider(CUSTOM_IMAP).unwrap().servers.is_none());
        assert!(IMAP_PROVIDERS.iter().all(|provider| {
            provider
                .servers
                .is_none_or(|servers| matches!(servers.smtp_port, 465 | 587))
        }));

        let preset = fields([" demo@icloud.test ", "app-pass", "ignored", "", "", "", ""]);
        let input = serde_json::to_value(imap_setup("icloud", &preset).unwrap()).unwrap();
        assert_eq!(
            input,
            serde_json::json!({"provider": "icloud", "email": "demo@icloud.test", "password": "app-pass"})
        );
        assert!(imap_setup("icloud", &fields(["demo", "x", "", "", "", "", ""])).is_err());
        assert!(imap_setup("microsoft", &preset).is_err());
    }

    #[test]
    fn gmail_preset_requires_a_google_app_password() {
        let mut gmail = fields(["demo@gmail.test", "regular", "", "", "", "", ""]);
        assert!(imap_setup("gmail-imap", &gmail).is_err());
        gmail[1] = "abcd efgh ijkl mnop".into();
        let input = serde_json::to_value(imap_setup("gmail-imap", &gmail).unwrap()).unwrap();
        assert_eq!(input["provider"], "gmail-imap");
        assert_eq!(input["password"], "abcd efgh ijkl mnop");
    }

    #[test]
    fn account_status_and_history_controls_use_fixed_text() {
        assert_eq!(
            account_status(Some("queued"), true),
            "Connection retry queued."
        );
        assert_eq!(account_status(Some("running"), false), "Mail sync running.");
        assert_eq!(
            account_status(Some("Provider said: secret detail"), true),
            "Connection needs attention. Retry connection."
        );
        assert_eq!(
            account_status(None, false),
            "Connected. Cached mail may be incomplete."
        );
        assert_eq!(provider_name("microsoft"), "Outlook / Microsoft 365");
        assert_eq!(provider_name("fastmail"), "Fastmail");
        assert_eq!(history_action("running"), ("stop", "Stop"));
        assert_eq!(history_action("failed"), ("resume", "Resume"));
        assert_eq!(history_action("complete"), ("start", "Start again"));
        assert_eq!(history_action("idle"), ("start", "Start"));
        assert_eq!(history_status("complete", 2), "Complete with omissions");
        assert_eq!(history_status("idle", 0), "Not started");
    }
}
