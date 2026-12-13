//! Privacy word list management and learned owner-name extraction for Settings.
//!
//! Mirrors the Electron reference (`shared/privacy.ts`) and `server-rs`
//! (`http/settings.rs`, `native_reader.rs`) so GPUI Settings stays in sync
//! with the service's redaction engine.

use std::collections::{HashMap, HashSet};

use crate::mail::{Account, PrivacyWords, Summary};

pub const PRIVACY_WORDS_HIDDEN_MAX: usize = 12;
pub const PRIVACY_WORDS_VISIBLE_MAX: usize = 64;
pub const PRIVACY_WORD_LENGTH_MAX: usize = 100;
pub const PRIVACY_WORD_WORDS_MAX: usize = 6;
pub const LEARNED_OWNER_NAMES_MAX: usize = 4;
pub const LEARNED_NAMES_BUDGET: usize = 24;
pub const PRIVACY_MASK: &str = "••••••••";

const JS_WHITESPACE: &str = concat!(
    "\u{0009}\u{000a}\u{000b}\u{000c}\u{000d} \u{00a0}\u{1680}\u{2000}\u{2001}\u{2002}",
    "\u{2003}\u{2004}\u{2005}\u{2006}\u{2007}\u{2008}\u{2009}\u{200a}\u{2028}\u{2029}",
    "\u{202f}\u{205f}\u{3000}\u{feff}",
);

const COMMON_WORDS: [&str; 24] = [
    "the",
    "and",
    "of",
    "to",
    "a",
    "an",
    "in",
    "on",
    "at",
    "by",
    "for",
    "from",
    "with",
    "or",
    "my",
    "your",
    "our",
    "dear",
    "customer",
    "member",
    "user",
    "subscriber",
    "valued",
    "team",
];

const HONORIFICS: [&str; 5] = ["mr", "mrs", "ms", "mx", "dr"];

fn is_js_whitespace(c: char) -> bool {
    c.is_whitespace() || JS_WHITESPACE.contains(c)
}

/// Trims and collapses internal whitespace runs to single ASCII spaces.
pub fn clean_word(value: &str) -> String {
    value
        .split(is_js_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Validates a user-entered word for Always hide / Never hide.
pub fn validate_privacy_word(raw: &str) -> Result<String, &'static str> {
    let word = clean_word(raw);
    if word.is_empty() || !word.chars().any(char::is_alphabetic) {
        return Err("Enter a name or word containing at least one letter.");
    }
    if word.encode_utf16().count() > PRIVACY_WORD_LENGTH_MAX {
        return Err("Use at most 100 characters.");
    }
    if word
        .split([' ', '+'])
        .filter(|part| !part.is_empty())
        .count()
        > PRIVACY_WORD_WORDS_MAX
    {
        return Err("Use at most 6 words.");
    }
    Ok(word)
}

/// Adds a word to `Always hide`, removing any case-insensitive duplicate from `Never hide`.
pub fn add_hidden_word(words: &PrivacyWords, raw: &str) -> Result<PrivacyWords, &'static str> {
    let word = validate_privacy_word(raw)?;
    let key = word.to_lowercase();
    let mut hidden = words.hidden.clone();
    if let Some(existing) = hidden.iter_mut().find(|item| item.to_lowercase() == key) {
        *existing = word;
    } else {
        if hidden.len() >= PRIVACY_WORDS_HIDDEN_MAX {
            return Err("The hidden list is full (12 names).");
        }
        hidden.push(word);
    }
    let visible = words
        .visible
        .iter()
        .filter(|item| item.to_lowercase() != key)
        .cloned()
        .collect();
    Ok(PrivacyWords { hidden, visible })
}

/// Removes a word from `Always hide`.
pub fn remove_hidden_word(words: &PrivacyWords, target: &str) -> PrivacyWords {
    PrivacyWords {
        hidden: words
            .hidden
            .iter()
            .filter(|item| item.as_str() != target)
            .cloned()
            .collect(),
        visible: words.visible.clone(),
    }
}

/// Adds a word to `Never hide`, removing any case-insensitive duplicate from `Always hide`.
pub fn add_visible_word(words: &PrivacyWords, raw: &str) -> Result<PrivacyWords, &'static str> {
    let word = validate_privacy_word(raw)?;
    let key = word.to_lowercase();
    let mut visible = words.visible.clone();
    if let Some(existing) = visible.iter_mut().find(|item| item.to_lowercase() == key) {
        *existing = word;
    } else {
        if visible.len() >= PRIVACY_WORDS_VISIBLE_MAX {
            return Err("The visible list is full (64 names).");
        }
        visible.push(word);
    }
    let hidden = words
        .hidden
        .iter()
        .filter(|item| item.to_lowercase() != key)
        .cloned()
        .collect();
    Ok(PrivacyWords { hidden, visible })
}

/// Removes a word from `Never hide`.
pub fn remove_visible_word(words: &PrivacyWords, target: &str) -> PrivacyWords {
    PrivacyWords {
        hidden: words.hidden.clone(),
        visible: words
            .visible
            .iter()
            .filter(|item| item.as_str() != target)
            .cloned()
            .collect(),
    }
}

fn unquote(value: &str) -> String {
    let Some(inner) = value.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return value.to_owned();
    };
    let mut chars = inner.chars();
    let mut result = String::new();
    while let Some(c) = chars.next() {
        result.push(if c == '\\' {
            chars.next().unwrap_or(c)
        } else {
            c
        });
    }
    result
}

fn recipient_entries(header: &str) -> Vec<(String, String)> {
    let mut names = Vec::new();
    let mut start = 0;
    let mut angle = None;
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in header.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        if quoted && c == '\\' {
            escaped = true;
            continue;
        }
        if c == '"' && angle.is_none() {
            quoted = !quoted;
            continue;
        }
        if quoted {
            continue;
        }
        match c {
            '<' => angle = Some(i),
            '>' if angle.is_some() => {
                let left = angle.take().unwrap();
                let name = unquote(header[start..left].trim_matches(is_js_whitespace));
                if !name.is_empty() {
                    names.push((
                        name,
                        header[left + 1..i]
                            .trim_matches(is_js_whitespace)
                            .to_lowercase(),
                    ));
                }
                start = i + 1;
            }
            ':' | ';' if angle.is_none() => start = i + 1,
            ',' if angle.is_none() => {
                let preceding = header[start..i].trim_matches(is_js_whitespace);
                if preceding.is_empty() || preceding.contains('@') {
                    start = i + 1;
                }
            }
            _ => (),
        }
    }
    names
}

const UNICODE_MARK_RANGES: &[(u32, u32)] = &[
    (0x0300, 0x036F), (0x0483, 0x0489), (0x0591, 0x05BD), (0x05BF, 0x05BF),
    (0x05C1, 0x05C2), (0x05C4, 0x05C5), (0x05C7, 0x05C7), (0x0610, 0x061A),
    (0x064B, 0x065F), (0x0670, 0x0670), (0x06D6, 0x06DC), (0x06DF, 0x06E4),
    (0x06E7, 0x06E8), (0x06EA, 0x06ED), (0x0711, 0x0711), (0x0730, 0x074A),
    (0x07A6, 0x07B0), (0x07EB, 0x07F3), (0x07FD, 0x07FD), (0x0816, 0x0819),
    (0x081B, 0x0823), (0x0825, 0x0827), (0x0829, 0x082D), (0x0859, 0x085B),
    (0x08D3, 0x08E1), (0x08E3, 0x0903), (0x093A, 0x093C), (0x093E, 0x094F),
    (0x0951, 0x0957), (0x0962, 0x0963), (0x0981, 0x0983), (0x09BC, 0x09BC),
    (0x09BE, 0x09C4), (0x09C7, 0x09C8), (0x09CB, 0x09CD), (0x09D7, 0x09D7),
    (0x09E2, 0x09E3), (0x09FE, 0x09FE), (0x0A01, 0x0A03), (0x0A3C, 0x0A3C),
    (0x0A3E, 0x0A42), (0x0A47, 0x0A48), (0x0A4B, 0x0A4D), (0x0A51, 0x0A51),
    (0x0A70, 0x0A71), (0x0A75, 0x0A75), (0x0A81, 0x0A83), (0x0ABC, 0x0ABC),
    (0x0ABE, 0x0AC5), (0x0AC7, 0x0AC9), (0x0ACB, 0x0ACD), (0x0AE2, 0x0AE3),
    (0x0AFA, 0x0AFF), (0x0B01, 0x0B03), (0x0B3C, 0x0B3C), (0x0B3E, 0x0B44),
    (0x0B47, 0x0B48), (0x0B4B, 0x0B4D), (0x0B55, 0x0B57), (0x0B62, 0x0B63),
    (0x0B82, 0x0B82), (0x0BBE, 0x0BC2), (0x0BC6, 0x0BC8), (0x0BCA, 0x0BCD),
    (0x0BD7, 0x0BD7), (0x0C00, 0x0C04), (0x0C3E, 0x0C44), (0x0C46, 0x0C48),
    (0x0C4A, 0x0C4D), (0x0C55, 0x0C56), (0x0C62, 0x0C63), (0x0C81, 0x0C83),
    (0x0CBC, 0x0CBC), (0x0CBE, 0x0CC4), (0x0CC6, 0x0CC8), (0x0CCA, 0x0CCD),
    (0x0CD5, 0x0CD6), (0x0CE2, 0x0CE3), (0x0D00, 0x0D03), (0x0D3B, 0x0D3C),
    (0x0D3E, 0x0D44), (0x0D46, 0x0D48), (0x0D4A, 0x0D4D), (0x0D57, 0x0D57),
    (0x0D62, 0x0D63), (0x0D81, 0x0D83), (0x0DCA, 0x0DCA), (0x0DCF, 0x0DD4),
    (0x0DD6, 0x0DD6), (0x0DD8, 0x0DDF), (0x0DF2, 0x0DF3), (0x0E31, 0x0E31),
    (0x0E34, 0x0E3A), (0x0E47, 0x0E4E), (0x0EB1, 0x0EB1), (0x0EB4, 0x0EBC),
    (0x0EC8, 0x0ECD), (0x0F18, 0x0F19), (0x0F35, 0x0F35), (0x0F37, 0x0F37),
    (0x0F39, 0x0F39), (0x0F3E, 0x0F3F), (0x0F71, 0x0F84), (0x0F86, 0x0F87),
    (0x0F8D, 0x0F97), (0x0F99, 0x0FBC), (0x0FC6, 0x0FC6), (0x102B, 0x103E),
    (0x1056, 0x1059), (0x105E, 0x1060), (0x1062, 0x1064), (0x1067, 0x106D),
    (0x1071, 0x1074), (0x1082, 0x108D), (0x108F, 0x108F), (0x109A, 0x109D),
    (0x135D, 0x135F), (0x1712, 0x1714), (0x1732, 0x1734), (0x1752, 0x1753),
    (0x1772, 0x1773), (0x17B4, 0x17D3), (0x17DD, 0x17DD), (0x180B, 0x180D),
    (0x1885, 0x1886), (0x18A9, 0x18A9), (0x1920, 0x192B), (0x1930, 0x193B),
    (0x1A17, 0x1A1B), (0x1A55, 0x1A5E), (0x1A60, 0x1A7C), (0x1A7F, 0x1A7F),
    (0x1AB0, 0x1AC0), (0x1B00, 0x1B04), (0x1B34, 0x1B44), (0x1B6B, 0x1B73),
    (0x1B80, 0x1B82), (0x1BA1, 0x1BAD), (0x1BE6, 0x1BF3), (0x1C24, 0x1C37),
    (0x1CD0, 0x1CD2), (0x1CD4, 0x1CE8), (0x1CED, 0x1CED), (0x1CF4, 0x1CF4),
    (0x1CF7, 0x1CF9), (0x1DC0, 0x1DF9), (0x1DFB, 0x1DFF), (0x20D0, 0x20F0),
    (0x2CEF, 0x2CF1), (0x2D7F, 0x2D7F), (0x2DE0, 0x2DFF), (0x302A, 0x302F),
    (0x3099, 0x309A), (0xA66F, 0xA672), (0xA674, 0xA67D), (0xA69E, 0xA69F),
    (0xA6F0, 0xA6F1), (0xA802, 0xA802), (0xA806, 0xA806), (0xA80B, 0xA80B),
    (0xA823, 0xA827), (0xA82C, 0xA82C), (0xA880, 0xA881), (0xA8B4, 0xA8C5),
    (0xA8E0, 0xA8F1), (0xA8FF, 0xA8FF), (0xA926, 0xA92D), (0xA947, 0xA953),
    (0xA980, 0xA983), (0xA9B3, 0xA9C0), (0xA9E5, 0xA9E5), (0xAA29, 0xAA36),
    (0xAA43, 0xAA43), (0xAA4C, 0xAA4D), (0xAA7B, 0xAA7D), (0xAAB0, 0xAAB0),
    (0xAAB2, 0xAAB4), (0xAAB7, 0xAAB8), (0xAABE, 0xAABF), (0xAAC1, 0xAAC1),
    (0xAAEB, 0xAAEF), (0xAAF5, 0xAAF6), (0xABE3, 0xABEA), (0xABEC, 0xABED),
    (0xFB1E, 0xFB1E), (0xFE00, 0xFE0F), (0xFE20, 0xFE2F), (0x101FD, 0x101FD),
    (0x102E0, 0x102E0), (0x10376, 0x1037A), (0x10A01, 0x10A03), (0x10A05, 0x10A06),
    (0x10A0C, 0x10A0F), (0x10A38, 0x10A3A), (0x10A3F, 0x10A3F), (0x10AE5, 0x10AE6),
    (0x10D24, 0x10D27), (0x10EAB, 0x10EAC), (0x10F46, 0x10F50), (0x11000, 0x11002),
    (0x11038, 0x11046), (0x1107F, 0x11082), (0x110B0, 0x110BA), (0x11100, 0x11102),
    (0x11127, 0x11134), (0x11145, 0x11146), (0x11173, 0x11173), (0x11180, 0x11182),
    (0x111B3, 0x111C0), (0x111C9, 0x111CC), (0x111CE, 0x111CF), (0x1122C, 0x11237),
    (0x1123E, 0x1123E), (0x112DF, 0x112EA), (0x11300, 0x11303), (0x1133B, 0x1133C),
    (0x1133E, 0x11344), (0x11347, 0x11348), (0x1134B, 0x1134D), (0x11357, 0x11357),
    (0x11362, 0x11363), (0x11366, 0x1136C), (0x11370, 0x11374), (0x11435, 0x11446),
    (0x1145E, 0x1145E), (0x114B0, 0x114C3), (0x115AF, 0x115B5), (0x115B8, 0x115C0),
    (0x115DC, 0x115DD), (0x11630, 0x11640), (0x116AB, 0x116B7), (0x1171D, 0x1172B),
    (0x1182C, 0x1183A), (0x11930, 0x11935), (0x11937, 0x11938), (0x1193B, 0x1193E),
    (0x11940, 0x11940), (0x11942, 0x11943), (0x119D1, 0x119D7), (0x119DA, 0x119E0),
    (0x119E4, 0x119E4), (0x11A01, 0x11A0A), (0x11A33, 0x11A39), (0x11A3B, 0x11A3E),
    (0x11A47, 0x11A47), (0x11A51, 0x11A5B), (0x11A8A, 0x11A99), (0x11C2F, 0x11C36),
    (0x11C38, 0x11C3F), (0x11C92, 0x11CA7), (0x11CA9, 0x11CB6), (0x11D31, 0x11D36),
    (0x11D3A, 0x11D3A), (0x11D3C, 0x11D3D), (0x11D3F, 0x11D45), (0x11D47, 0x11D47),
    (0x11D8A, 0x11D8E), (0x11D90, 0x11D91), (0x11D93, 0x11D97), (0x11EF3, 0x11EF6),
    (0x16AF0, 0x16AF4), (0x16B30, 0x16B36), (0x16F4F, 0x16F4F), (0x16F51, 0x16F87),
    (0x16F8F, 0x16F92), (0x16FE4, 0x16FE4), (0x16FF0, 0x16FF1), (0x1BC9D, 0x1BC9E),
    (0x1D165, 0x1D169), (0x1D16D, 0x1D172), (0x1D17B, 0x1D182), (0x1D185, 0x1D18B),
    (0x1D1AA, 0x1D1AD), (0x1D242, 0x1D244), (0x1DA00, 0x1DA36), (0x1DA3B, 0x1DA6C),
    (0x1DA75, 0x1DA75), (0x1DA84, 0x1DA84), (0x1DA9B, 0x1DA9F), (0x1DAA1, 0x1DAAF),
    (0x1E000, 0x1E006), (0x1E008, 0x1E018), (0x1E01B, 0x1E021), (0x1E023, 0x1E024),
    (0x1E026, 0x1E02A), (0x1E130, 0x1E136), (0x1E2EC, 0x1E2EF), (0x1E8D0, 0x1E8D6),
    (0x1E944, 0x1E94A), (0xE0100, 0xE01EF),
];

fn is_combining_mark(c: char) -> bool {
    let cp = c as u32;
    UNICODE_MARK_RANGES
        .binary_search_by(|&(start, end)| {
            if cp < start {
                std::cmp::Ordering::Greater
            } else if cp > end {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

fn is_name_part(part: &str) -> bool {
    let mut chars = part.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_alphabetic() {
        return false;
    }
    if !chars.all(|c| c.is_alphabetic() || is_combining_mark(c) || matches!(c, '’' | '\'' | '-'))
    {
        return false;
    }
    let lower = part.to_lowercase();
    !HONORIFICS.contains(&lower.as_str())
}

fn private_names(candidates: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result = candidates
        .into_iter()
        .map(|name| clean_word(&name))
        .filter(|name| name.chars().any(char::is_alphabetic))
        .collect::<Vec<_>>();
    let parts = result
        .iter()
        .flat_map(|name| name.split([',', ' ']))
        .filter(|part| is_name_part(part))
        .map(ToOwned::to_owned)
        .collect::<Vec<_>>();
    result.extend(parts);
    unique_names(result)
}

fn unique_names(candidates: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut result = Vec::new();
    let mut seen = HashSet::new();
    for name in candidates {
        if !name.is_empty() && seen.insert(name.to_lowercase()) {
            result.push(name);
        }
    }
    result
}

fn owner_sender(mail: &Summary, emails: &HashSet<String>) -> Option<String> {
    let sender = mail.sender.as_str();
    let address = mail
        .address
        .as_deref()
        .unwrap_or("")
        .trim_matches(is_js_whitespace)
        .to_lowercase();
    if sender.is_empty() || sender == "Unknown sender" || !emails.contains(&address) {
        return None;
    }
    if sender.contains('<') {
        recipient_entries(sender).into_iter().next().map(|(n, _)| n)
    } else if sender.contains('@') {
        None
    } else {
        Some(unquote(sender))
    }
}

/// Derives the owner's learned display names and name parts from cached mail.
pub fn learned_owner_names(accounts: &[Account], messages: &[Summary]) -> Vec<String> {
    let emails: HashSet<String> = accounts
        .iter()
        .map(|account| account.email.trim_matches(is_js_whitespace).to_lowercase())
        .collect();
    let mut learned: Vec<(String, usize, bool)> = Vec::new();
    let mut indices: HashMap<String, usize> = HashMap::new();

    for mail in messages {
        let mut seen = HashSet::new();
        let received = [
            mail.to.as_deref().unwrap_or(""),
            mail.cc.as_deref().unwrap_or(""),
        ]
        .into_iter()
        .flat_map(recipient_entries)
        .filter(|(_, email)| emails.contains(email))
        .map(|(name, _)| (name, false));
        let sent = (mail.direction.as_deref() == Some("sent"))
            .then(|| owner_sender(mail, &emails))
            .flatten()
            .map(|name| (name, true));

        for (candidate, is_sent) in received.chain(sent) {
            if is_sent {
                seen.clear();
            }
            let name = clean_word(&candidate);
            let key = name.to_lowercase();
            let words = name.split([' ', '+']).filter(|s| !s.is_empty()).count();
            let length = name.encode_utf16().count();
            if name.contains('@')
                || !name.chars().any(char::is_alphabetic)
                || (if is_sent {
                    length > 100 || words > 8
                } else {
                    length > 60
                        || words > 4
                        || key
                            .split([' ', ','])
                            .filter(|word| !word.is_empty())
                            .all(|word| COMMON_WORDS.contains(&word))
                })
                || !seen.insert(key.clone())
            {
                continue;
            }
            let index = *indices.entry(key).or_insert_with(|| {
                let idx = learned.len();
                learned.push((name, 0, false));
                idx
            });
            learned[index].1 += 1;
            learned[index].2 |= is_sent;
        }
    }

    learned.retain(|(_, count, sent)| *sent || *count >= 2);
    learned.sort_by_key(|(_, count, sent)| (std::cmp::Reverse(*sent), std::cmp::Reverse(*count)));

    let mut top: Vec<(String, bool)> = Vec::new();
    for (name, _, sent) in learned {
        if top.len() >= LEARNED_OWNER_NAMES_MAX {
            break;
        }
        let candidate_names = top
            .iter()
            .map(|(n, _)| n.clone())
            .chain(std::iter::once(name.clone()));
        if private_names(candidate_names).len() <= LEARNED_NAMES_BUDGET {
            top.push((name, sent));
        }
    }

    let sent_parts: HashSet<String> = private_names(
        top.iter()
            .filter(|(_, sent)| *sent)
            .map(|(name, _)| name.clone()),
    )
    .into_iter()
    .map(|name| name.to_lowercase())
    .collect();

    private_names(top.into_iter().map(|(name, _)| name))
        .into_iter()
        .filter(|name| {
            let key = name.to_lowercase();
            !(name.len() == 1 && name.as_bytes()[0].is_ascii_alphabetic())
                && (sent_parts.contains(&key) || !COMMON_WORDS.contains(&key.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(email: &str) -> Account {
        Account {
            id: "acc-1".into(),
            provider: "imap".into(),
            name: Some("Main".into()),
            email: email.into(),
            sync_status: None,
            sync_failure: None,
            error: None,
        }
    }

    fn summary(
        sender: &str,
        address: Option<&str>,
        to: Option<&str>,
        cc: Option<&str>,
        direction: Option<&str>,
    ) -> Summary {
        Summary {
            id: "m-1".into(),
            account_id: "acc-1".into(),
            content_version: "1".into(),
            sender: sender.into(),
            address: address.map(ToOwned::to_owned),
            reply_to: None,
            message_id: None,
            thread_id: None,
            in_reply_to: None,
            references: None,
            to: to.map(ToOwned::to_owned),
            cc: cc.map(ToOwned::to_owned),
            subject: "Hello".into(),
            preview: String::new(),
            date: 1,
            unread: false,
            pinned: false,
            relevance: 0,
            archived: false,
            snoozed_until: None,
            direction: direction.map(ToOwned::to_owned),
            inbox_tab: "primary".into(),
            handled: None,
            attachments: Vec::new(),
        }
    }

    #[test]
    fn validates_and_cleans_privacy_words() {
        assert_eq!(
            validate_privacy_word("  Jane   Doe  "),
            Ok("Jane Doe".to_owned())
        );
        assert!(validate_privacy_word("   ").is_err());
        assert!(validate_privacy_word("12345").is_err());
        assert!(validate_privacy_word(&"a".repeat(101)).is_err());
        assert!(validate_privacy_word("one two three four five six seven").is_err());
        assert!(validate_privacy_word("one two three four five six").is_ok());
    }

    #[test]
    fn hidden_and_visible_lists_deduplicate_and_resolve_conflicts() {
        let words = PrivacyWords::default();
        let words = add_hidden_word(&words, "  Acme  Corp ").unwrap();
        assert_eq!(words.hidden, vec!["Acme Corp"]);

        // Updating casing replaces in place rather than duplicating.
        let words = add_hidden_word(&words, "acme corp").unwrap();
        assert_eq!(words.hidden, vec!["acme corp"]);

        // Moving to visible removes from hidden case-insensitively.
        let words = add_visible_word(&words, "ACME CORP").unwrap();
        assert!(words.hidden.is_empty());
        assert_eq!(words.visible, vec!["ACME CORP"]);

        // Moving back to hidden removes from visible.
        let words = add_hidden_word(&words, "Acme Corp").unwrap();
        assert_eq!(words.hidden, vec!["Acme Corp"]);
        assert!(words.visible.is_empty());

        let words = remove_hidden_word(&words, "Acme Corp");
        assert!(words.hidden.is_empty());
    }

    #[test]
    fn enforces_hidden_and_visible_caps() {
        let mut words = PrivacyWords::default();
        for i in 0..PRIVACY_WORDS_HIDDEN_MAX {
            words = add_hidden_word(&words, &format!("Hidden{i}")).unwrap();
        }
        assert!(add_hidden_word(&words, "HiddenExtra").is_err());
        // Updating an existing entry still works at capacity.
        assert!(add_hidden_word(&words, "hidden0").is_ok());

        let mut visible_words = PrivacyWords::default();
        for i in 0..PRIVACY_WORDS_VISIBLE_MAX {
            visible_words = add_visible_word(&visible_words, &format!("Biz{i}")).unwrap();
        }
        assert!(add_visible_word(&visible_words, "BizExtra").is_err());
    }

    #[test]
    fn learns_owner_names_from_to_cc_and_sent_mail() {
        let accounts = vec![account("alex@example.com")];
        let messages = vec![
            // Single received message is not enough yet.
            summary(
                "Sender One",
                Some("sender1@other.test"),
                Some("Once Only <alex@example.com>"),
                None,
                Some("received"),
            ),
            // Two received messages (To + Cc across two messages) qualify.
            summary(
                "Sender Two",
                Some("sender2@other.test"),
                Some("\"Alex M. Rivera\" <alex@example.com>, Bob <bob@other.test>"),
                Some("Alex M. Rivera <alex@example.com>"),
                Some("received"),
            ),
            summary(
                "Sender Three",
                Some("sender3@other.test"),
                Some("Bob <bob@other.test>"),
                Some("Alex M. Rivera <alex@example.com>"),
                Some("received"),
            ),
            // Common-word received phrase is ignored.
            summary(
                "Store",
                Some("store@shop.test"),
                Some("Valued Customer <alex@example.com>"),
                None,
                Some("received"),
            ),
            summary(
                "Store",
                Some("store@shop.test"),
                Some("Valued Customer <alex@example.com>"),
                None,
                Some("received"),
            ),
            // Single sent message qualifies and ranks ahead of received.
            summary(
                "Dr. Alex Rivera",
                Some("alex@example.com"),
                Some("Bob <bob@other.test>"),
                None,
                Some("sent"),
            ),
        ];

        let learned = learned_owner_names(&accounts, &messages);
        assert!(learned.contains(&"Dr. Alex Rivera".to_owned()));
        assert!(learned.contains(&"Alex M. Rivera".to_owned()));
        assert!(learned.contains(&"Alex".to_owned()));
        assert!(learned.contains(&"Rivera".to_owned()));
        // Single-letter middle initial and honorifics are excluded.
        assert!(!learned.iter().any(|n| n.eq_ignore_ascii_case("m")));
        assert!(!learned.iter().any(|n| n.eq_ignore_ascii_case("dr")));
        // Common words and single-message received names are excluded.
        assert!(!learned.iter().any(|n| n.contains("Valued")));
        assert!(!learned.iter().any(|n| n.contains("Once")));
        // Non-owner recipients are excluded.
        assert!(!learned.iter().any(|n| n == "Bob"));
    }

    #[test]
    fn learns_name_parts_with_indic_combining_marks() {
        let accounts = vec![account("priya@example.com")];
        let messages = vec![summary(
            "प्रिया शर्मा",
            Some("priya@example.com"),
            Some("Bob <bob@other.test>"),
            None,
            Some("sent"),
        )];

        let learned = learned_owner_names(&accounts, &messages);
        assert!(learned.contains(&"प्रिया शर्मा".to_owned()));
        assert!(learned.contains(&"प्रिया".to_owned()));
        assert!(learned.contains(&"शर्मा".to_owned()));
    }
}
