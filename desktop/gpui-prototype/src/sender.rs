//! Sender identity shared by the native list and its authenticated logo client.
//! Match the service policy: consumer mail gets an initial, not a provider logo.
pub fn logo_domain(address: &str) -> Option<String> {
    let trimmed = address.trim();
    let addr = trimmed
        .rsplit_once('<')
        .and_then(|(_, rest)| rest.split_once('>').map(|(inner, _)| inner))
        .unwrap_or(trimmed);
    let host = addr.rsplit('@').next()?.trim().to_ascii_lowercase();
    let host = host
        .trim_end_matches('.')
        .strip_prefix("www.")
        .unwrap_or(host.trim_end_matches('.'));
    let labels: Vec<_> = host.split('.').collect();
    if host.len() > 253
        || labels.len() < 2
        || !labels.iter().all(|part| {
            !part.is_empty()
                && part.as_bytes()[0].is_ascii_alphanumeric()
                && part.as_bytes()[part.len() - 1].is_ascii_alphanumeric()
                && part
                    .bytes()
                    .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == b'-')
        })
        || !labels.last()?.bytes().all(|ch| ch.is_ascii_lowercase())
        || labels.last()?.len() < 2
        || host.starts_with("gmx.")
        || matches!(
            host,
            "gmail.com"
                | "googlemail.com"
                | "outlook.com"
                | "hotmail.com"
                | "live.com"
                | "msn.com"
                | "yahoo.com"
                | "ymail.com"
                | "icloud.com"
                | "me.com"
                | "mac.com"
                | "aol.com"
                | "proton.me"
                | "protonmail.com"
                | "mail.com"
                | "zoho.com"
                | "fastmail.com"
                | "hey.com"
                | "yandex.com"
                | "qq.com"
                | "163.com"
                | "126.com"
        )
    {
        return None;
    }
    Some(host.to_owned())
}

pub fn tone(address: &str) -> usize {
    address.to_lowercase().bytes().fold(0usize, |hash, ch| {
        hash.wrapping_mul(31).wrapping_add(ch as usize)
    }) % 6
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logo_identity_excludes_personal_and_invalid_hosts() {
        assert_eq!(
            logo_domain("Bot@WWW.GitHub.com."),
            Some("github.com".into())
        );
        assert_eq!(
            logo_domain("GitHub <notifications@github.com>"),
            Some("github.com".into())
        );
        for value in [
            "person@gmail.com",
            "Person <person@gmail.com>",
            "person@gmx.net",
            "person@icloud.com",
            "https://github.com",
            "../local",
            "a@-bad.com",
            "a@host.42",
            "a@localhost",
        ] {
            assert_eq!(logo_domain(value), None, "{value}");
        }
        assert_eq!(tone("ALICE@example.com"), tone("alice@example.com"));
    }
}
