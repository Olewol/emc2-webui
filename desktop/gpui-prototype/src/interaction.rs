//! Interaction preferences: email opening mode, mouse/touch navigation, and
//! customizable keyboard shortcuts with two-key sequence support.

use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use serde::{Deserialize, Serialize};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Duration window (in milliseconds) within which the second letter of a
/// two-key sequence shortcut must be pressed.
pub const SEQUENCE_TIMEOUT_MS: u64 = 1500;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpeningMode {
    #[default]
    Double,
    Single,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShortcutGroup {
    Navigation,
    MailActions,
    App,
}

impl ShortcutGroup {
    pub const ALL: [Self; 3] = [Self::Navigation, Self::MailActions, Self::App];

    pub fn label(self) -> &'static str {
        match self {
            Self::Navigation => "Navigation",
            Self::MailActions => "Mail actions",
            Self::App => "App",
        }
    }

    pub fn actions(self) -> impl Iterator<Item = InteractionAction> {
        InteractionAction::ALL
            .into_iter()
            .filter(move |action| action.group() == self)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum InteractionAction {
    // Navigation
    Next,
    Previous,
    Open,
    Important,
    Other,
    Search,
    Back,
    Forward,
    GoInbox,
    GoSent,
    GoDrafts,
    GoAll,
    GoPinned,
    GoSnoozed,
    ReturnToList,
    // Mail actions
    Compose,
    ForwardMail,
    Reply,
    Done,
    Snooze,
    SelectMail,
    Pin,
    ReplyAll,
    Unread,
    Inbox,
    Read,
    Teach,
    // App
    Density,
    Sidebar,
    Privacy,
    Settings,
    Help,
}

impl InteractionAction {
    pub const ALL: [Self; 32] = [
        Self::Next,
        Self::Previous,
        Self::Open,
        Self::Important,
        Self::Other,
        Self::Search,
        Self::Back,
        Self::Forward,
        Self::GoInbox,
        Self::GoSent,
        Self::GoDrafts,
        Self::GoAll,
        Self::GoPinned,
        Self::GoSnoozed,
        Self::ReturnToList,
        Self::Compose,
        Self::ForwardMail,
        Self::Reply,
        Self::Done,
        Self::Snooze,
        Self::SelectMail,
        Self::Pin,
        Self::ReplyAll,
        Self::Unread,
        Self::Inbox,
        Self::Read,
        Self::Teach,
        Self::Density,
        Self::Sidebar,
        Self::Privacy,
        Self::Settings,
        Self::Help,
    ];

    /// Stable identifier used in persisted preferences (matches Electron ids).
    pub fn id(self) -> &'static str {
        match self {
            Self::Next => "next",
            Self::Previous => "previous",
            Self::Open => "open",
            Self::Important => "important",
            Self::Other => "other",
            Self::Search => "search",
            Self::Back => "back",
            Self::Forward => "forward",
            Self::GoInbox => "goInbox",
            Self::GoSent => "goSent",
            Self::GoDrafts => "goDrafts",
            Self::GoAll => "goAll",
            Self::GoPinned => "goPinned",
            Self::GoSnoozed => "goSnoozed",
            Self::ReturnToList => "returnToList",
            Self::Compose => "compose",
            Self::ForwardMail => "forwardMail",
            Self::Reply => "reply",
            Self::Done => "done",
            Self::Snooze => "snooze",
            Self::SelectMail => "selectMail",
            Self::Pin => "pin",
            Self::ReplyAll => "replyAll",
            Self::Unread => "unread",
            Self::Inbox => "inbox",
            Self::Read => "read",
            Self::Teach => "teach",
            Self::Density => "density",
            Self::Sidebar => "sidebar",
            Self::Privacy => "privacy",
            Self::Settings => "settings",
            Self::Help => "help",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Next => "Next email",
            Self::Previous => "Previous email",
            Self::Open => "Open email",
            Self::Important => "Inbox",
            Self::Other => "Next Inbox category",
            Self::Search => "Search",
            Self::Back => "Back",
            Self::Forward => "Forward",
            Self::GoInbox => "Go to Inbox",
            Self::GoSent => "Go to Sent",
            Self::GoDrafts => "Go to Drafts",
            Self::GoAll => "Go to All cached",
            Self::GoPinned => "Go to Pinned",
            Self::GoSnoozed => "Go to Snoozed",
            Self::ReturnToList => "Return to email list",
            Self::Compose => "Compose",
            Self::ForwardMail => "Forward message",
            Self::Reply => "Reply",
            Self::Done => "Archive",
            Self::Snooze => "Snooze",
            Self::SelectMail => "Toggle bulk selection",
            Self::Pin => "Pin / unpin email",
            Self::ReplyAll => "Reply all",
            Self::Unread => "Mark as unread",
            Self::Inbox => "Move to Inbox",
            Self::Read => "Mark as read",
            Self::Teach => "Teach sorting",
            Self::Density => "Comfortable / Compact",
            Self::Sidebar => "Show / hide sidebar",
            Self::Privacy => "Hide personal information on / off",
            Self::Settings => "Settings",
            Self::Help => "Keyboard shortcuts",
        }
    }

    pub fn group(self) -> ShortcutGroup {
        match self {
            Self::Next
            | Self::Previous
            | Self::Open
            | Self::Important
            | Self::Other
            | Self::Search
            | Self::Back
            | Self::Forward
            | Self::GoInbox
            | Self::GoSent
            | Self::GoDrafts
            | Self::GoAll
            | Self::GoPinned
            | Self::GoSnoozed
            | Self::ReturnToList => ShortcutGroup::Navigation,
            Self::Compose
            | Self::ForwardMail
            | Self::Reply
            | Self::Done
            | Self::Snooze
            | Self::SelectMail
            | Self::Pin
            | Self::ReplyAll
            | Self::Unread
            | Self::Inbox
            | Self::Read
            | Self::Teach => ShortcutGroup::MailActions,
            Self::Density | Self::Sidebar | Self::Privacy | Self::Settings | Self::Help => {
                ShortcutGroup::App
            }
        }
    }

    pub fn default_shortcut(self) -> Shortcut {
        match self {
            Self::Next => Shortcut::key("j"),
            Self::Previous => Shortcut::key("k"),
            Self::Open => Shortcut::key("o"),
            Self::Important => Shortcut::key("i"),
            Self::Other => Shortcut::shift("o"),
            Self::Search => Shortcut::key("/"),
            Self::Back => Shortcut::alt("ArrowLeft"),
            Self::Forward => Shortcut::alt("ArrowRight"),
            Self::GoInbox => Shortcut::sequence("g", "i"),
            Self::GoSent => Shortcut::sequence("g", "t"),
            Self::GoDrafts => Shortcut::sequence("g", "d"),
            Self::GoAll => Shortcut::sequence("g", "a"),
            Self::GoPinned => Shortcut::sequence("g", "s"),
            Self::GoSnoozed => Shortcut::sequence("g", "b"),
            Self::ReturnToList => Shortcut::key("u"),
            Self::Compose => Shortcut::key("c"),
            Self::ForwardMail => Shortcut::key("f"),
            Self::Reply => Shortcut::key("r"),
            Self::Done => Shortcut::key("e"),
            Self::Snooze => Shortcut::key("b"),
            Self::SelectMail => Shortcut::key("x"),
            Self::Pin => Shortcut::key("s"),
            Self::ReplyAll => Shortcut::key("a"),
            Self::Unread => Shortcut::shift("u"),
            Self::Inbox => Shortcut::key("v"),
            Self::Read => Shortcut::shift("i"),
            Self::Teach => Shortcut::key("m"),
            Self::Density => Shortcut::key("d"),
            Self::Sidebar => Shortcut::key("["),
            Self::Privacy => Shortcut::key("p"),
            Self::Settings => Shortcut::key(","),
            Self::Help => Shortcut::key("?"),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub struct Shortcut {
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prefix: Option<String>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub ctrl: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub meta: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub alt: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub shift: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_ascii_letter_str(value: &str) -> bool {
    matches!(value.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z'])
}

fn is_shiftable_key(key: &str) -> bool {
    is_ascii_letter_str(key)
        || matches!(
            key,
            "ArrowLeft" | "ArrowRight" | "ArrowUp" | "ArrowDown" | "Enter"
        )
}

fn normalize_key_name(key: &str) -> String {
    match key {
        "left" | "ArrowLeft" => "ArrowLeft".to_owned(),
        "right" | "ArrowRight" => "ArrowRight".to_owned(),
        "up" | "ArrowUp" => "ArrowUp".to_owned(),
        "down" | "ArrowDown" => "ArrowDown".to_owned(),
        "enter" | "Enter" => "Enter".to_owned(),
        "escape" | "Escape" => "Escape".to_owned(),
        "tab" | "Tab" => "Tab".to_owned(),
        "backspace" | "Backspace" => "Backspace".to_owned(),
        "delete" | "Delete" => "Delete".to_owned(),
        other if other.chars().count() == 1 => other.to_ascii_lowercase(),
        other => other.to_owned(),
    }
}

/// Returns true for bare modifier key names that should not complete capture.
pub fn is_modifier_key(key: &str) -> bool {
    matches!(
        key.to_ascii_lowercase().as_str(),
        "shift" | "control" | "ctrl" | "alt" | "meta" | "platform" | "super" | "fn" | "function"
    )
}

impl Shortcut {
    pub fn key(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            prefix: None,
            ctrl: false,
            meta: false,
            alt: false,
            shift: false,
        }
        .canonical()
    }

    pub fn shift(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            prefix: None,
            ctrl: false,
            meta: false,
            alt: false,
            shift: true,
        }
        .canonical()
    }

    pub fn alt(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            prefix: None,
            ctrl: false,
            meta: false,
            alt: true,
            shift: false,
        }
        .canonical()
    }

    pub fn sequence(prefix: impl Into<String>, key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            prefix: Some(prefix.into()),
            ctrl: false,
            meta: false,
            alt: false,
            shift: false,
        }
        .canonical()
    }

    /// Converts a GPUI keystroke's parts into a canonical `Shortcut`.
    pub fn from_keystroke(
        key: &str,
        key_char: Option<&str>,
        ctrl: bool,
        meta: bool,
        alt: bool,
        shift: bool,
    ) -> Self {
        // When Shift produces a punctuation symbol (e.g. Shift+/ -> "?"),
        // use the typed symbol so `?` matches regardless of keyboard layout.
        let resolved_key = if !ctrl
            && !meta
            && !alt
            && let Some(ch) = key_char
            && ch.chars().count() == 1
            && matches!(
                ch,
                "?" | "," | "." | "/" | ";" | "[" | "]" | "'" | "\\" | "+" | "-"
            ) {
            ch
        } else {
            key
        };
        Self {
            key: resolved_key.to_owned(),
            prefix: None,
            ctrl,
            meta,
            alt,
            shift,
        }
        .canonical()
    }

    pub fn canonical(&self) -> Self {
        let key = normalize_key_name(&self.key);
        let prefix = self
            .prefix
            .as_deref()
            .filter(|value| !value.is_empty())
            .map(str::to_ascii_lowercase);
        // Printable symbols already encode Shift in the character itself.
        let shift = self.shift && is_shiftable_key(&key);
        Self {
            key,
            prefix,
            ctrl: self.ctrl,
            meta: self.meta,
            alt: self.alt,
            shift,
        }
    }

    pub fn label(&self) -> String {
        let binding = self.canonical();
        let display_key = match binding.key.as_str() {
            "ArrowLeft" => "Left".to_owned(),
            "ArrowRight" => "Right".to_owned(),
            "ArrowUp" => "Up".to_owned(),
            "ArrowDown" => "Down".to_owned(),
            other if other.chars().count() == 1 => other.to_ascii_uppercase(),
            other => other.to_owned(),
        };
        let mut parts = Vec::new();
        if binding.ctrl {
            parts.push("Ctrl".to_owned());
        }
        if binding.meta {
            parts.push("Cmd".to_owned());
        }
        if binding.alt {
            parts.push("Alt".to_owned());
        }
        if binding.shift {
            parts.push("Shift".to_owned());
        }
        parts.push(display_key);
        let chord = parts.join("+");
        match binding.prefix {
            Some(prefix) => format!("{} then {chord}", prefix.to_ascii_uppercase()),
            None => chord,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct InteractionPreferences {
    pub opening: OpeningMode,
    pub mouse_history: bool,
    pub touch_navigation: bool,
    pub mail_gestures: bool,
    shortcuts: BTreeMap<InteractionAction, Shortcut>,
}

impl Default for InteractionPreferences {
    fn default() -> Self {
        let shortcuts = InteractionAction::ALL
            .into_iter()
            .map(|action| (action, action.default_shortcut()))
            .collect();
        Self {
            opening: OpeningMode::Double,
            mouse_history: true,
            touch_navigation: true,
            mail_gestures: true,
            shortcuts,
        }
    }
}

impl InteractionPreferences {
    pub fn shortcut(&self, action: InteractionAction) -> &Shortcut {
        self.shortcuts
            .get(&action)
            .expect("every InteractionAction has a shortcut")
    }

    pub fn shortcut_label(&self, action: InteractionAction) -> String {
        self.shortcut(action).label()
    }

    pub fn set_shortcut(
        &mut self,
        action: InteractionAction,
        shortcut: Shortcut,
    ) -> Result<(), String> {
        let canonical = shortcut.canonical();
        if let Some(error) = validate_shortcut(action, &canonical, self) {
            return Err(error);
        }
        self.shortcuts.insert(action, canonical);
        Ok(())
    }

    /// Returns whether any configured sequence shortcut begins with `letter`.
    pub fn has_sequence_prefix(&self, letter: &str) -> bool {
        let lowered = letter.to_ascii_lowercase();
        self.shortcuts
            .values()
            .any(|binding| binding.prefix.as_deref() == Some(lowered.as_str()))
    }

    /// Returns true if `binding` (with optional active sequence `prefix`) triggers `action`.
    pub fn matches_shortcut(
        &self,
        binding: &Shortcut,
        action: InteractionAction,
        prefix: Option<&str>,
        is_macos: bool,
    ) -> bool {
        let mut candidate = binding.canonical();
        if let Some(prefix) = prefix {
            candidate.prefix = Some(prefix.to_ascii_lowercase());
            candidate = candidate.canonical();
        }
        if &candidate == self.shortcut(action) {
            return true;
        }
        if prefix.is_some() {
            return false;
        }
        // Enter also opens when Open uses its default O binding and no other action uses Enter.
        if action == InteractionAction::Open
            && self.shortcut(InteractionAction::Open) == &InteractionAction::Open.default_shortcut()
            && candidate == Shortcut::key("Enter")
            && !InteractionAction::ALL
                .into_iter()
                .any(|other| other != InteractionAction::Open && self.shortcut(other) == &candidate)
        {
            return true;
        }
        // T stays a Teach sorting alias when Teach uses its default M binding.
        if action == InteractionAction::Teach
            && self.shortcut(InteractionAction::Teach)
                == &InteractionAction::Teach.default_shortcut()
            && candidate == Shortcut::key("t")
        {
            return true;
        }
        // On macOS, Cmd+[ and Cmd+] navigate Back and Forward.
        if is_macos
            && matches!(
                action,
                InteractionAction::Back | InteractionAction::Forward
            )
        {
            let expected = Shortcut {
                key: if action == InteractionAction::Back {
                    "[".to_owned()
                } else {
                    "]".to_owned()
                },
                prefix: None,
                ctrl: false,
                meta: true,
                alt: false,
                shift: false,
            };
            if candidate == expected {
                return true;
            }
        }
        false
    }

    /// Finds the first action matching `binding` (with optional active sequence `prefix`).
    pub fn find_matching_action(
        &self,
        binding: &Shortcut,
        prefix: Option<&str>,
        is_macos: bool,
    ) -> Option<InteractionAction> {
        InteractionAction::ALL
            .into_iter()
            .find(|&action| self.matches_shortcut(binding, action, prefix, is_macos))
    }

    pub fn parse_json(text: &str) -> Self {
        let Ok(stored) = serde_json::from_str::<StoredInteractionPreferences>(text) else {
            return Self::default();
        };
        let mut prefs = Self::default();
        if let Some(opening) = stored.opening {
            prefs.opening = opening;
        }
        if let Some(mouse_history) = stored.mouse_history {
            prefs.mouse_history = mouse_history;
        }
        if let Some(touch_navigation) = stored.touch_navigation {
            prefs.touch_navigation = touch_navigation;
        }
        if let Some(mail_gestures) = stored.mail_gestures {
            prefs.mail_gestures = mail_gestures;
        }
        let Some(raw_shortcuts) = stored.shortcuts else {
            return prefs;
        };
        let mut missing = Vec::new();
        for action in InteractionAction::ALL {
            if let Some(raw) = raw_shortcuts.get(action.id()) {
                prefs.shortcuts.insert(action, raw.canonical());
            } else {
                missing.push(action);
            }
        }
        // Preserve custom bindings and assign an unused fallback key to newly added actions.
        for action in missing {
            let default_binding = action.default_shortcut();
            if validate_shortcut(action, &default_binding, &prefs).is_none() {
                prefs.shortcuts.insert(action, default_binding);
                continue;
            }
            let fallback = ('a'..='z')
                .map(|ch| Shortcut::shift(ch.to_string()))
                .find(|candidate| validate_shortcut(action, candidate, &prefs).is_none());
            if let Some(candidate) = fallback {
                prefs.shortcuts.insert(action, candidate);
            }
        }
        if InteractionAction::ALL
            .into_iter()
            .any(|action| validate_shortcut(action, prefs.shortcut(action), &prefs).is_some())
        {
            prefs.shortcuts = Self::default().shortcuts;
        }
        prefs
    }

    pub fn serialize_json(&self) -> Result<String, serde_json::Error> {
        let shortcuts = InteractionAction::ALL
            .into_iter()
            .map(|action| (action.id().to_owned(), self.shortcut(action).canonical()))
            .collect();
        let stored = StoredInteractionPreferences {
            opening: Some(self.opening),
            mouse_history: Some(self.mouse_history),
            touch_navigation: Some(self.touch_navigation),
            mail_gestures: Some(self.mail_gestures),
            shortcuts: Some(shortcuts),
        };
        serde_json::to_string_pretty(&stored)
    }
}

#[derive(Serialize, Deserialize)]
struct StoredInteractionPreferences {
    #[serde(default)]
    opening: Option<OpeningMode>,
    #[serde(default, rename = "mouseHistory")]
    mouse_history: Option<bool>,
    #[serde(default, rename = "touchNavigation")]
    touch_navigation: Option<bool>,
    #[serde(default, rename = "mailGestures")]
    mail_gestures: Option<bool>,
    #[serde(default)]
    shortcuts: Option<BTreeMap<String, Shortcut>>,
}

/// Validates a candidate shortcut for `action` against reserved keys, modifiers,
/// sequence rules, and conflicts with other actions in `prefs`.
pub fn validate_shortcut(
    action: InteractionAction,
    shortcut: &Shortcut,
    prefs: &InteractionPreferences,
) -> Option<String> {
    let binding = shortcut.canonical();
    if let Some(prefix) = binding.prefix.as_deref() {
        if !is_ascii_letter_str(prefix)
            || !is_ascii_letter_str(&binding.key)
            || binding.ctrl
            || binding.meta
            || binding.alt
            || binding.shift
        {
            return Some("Sequences need two letters without modifiers.".to_owned());
        }
        if prefix == "t" {
            return Some("T is reserved as the Teach sorting alias.".to_owned());
        }
    }
    let navigation = binding.alt
        && !binding.ctrl
        && !binding.meta
        && !binding.shift
        && matches!(binding.key.as_str(), "ArrowLeft" | "ArrowRight");
    let allowed_key = matches!(
        binding.key.as_str(),
        "Enter" | "ArrowUp" | "ArrowDown"
    ) || navigation
        || matches!(
            binding.key.as_bytes(),
            [b'a'..=b'z'
                | b'0'..=b'9'
                | b','
                | b'.'
                | b'/'
                | b';'
                | b'['
                | b']'
                | b'\''
                | b'\\'
                | b'?']
        );
    if !allowed_key {
        return Some(
            "Choose a letter, punctuation key, Enter, or an arrow shortcut. Escape and editing keys are reserved."
                .to_owned(),
        );
    }
    if binding.ctrl || binding.meta || (binding.alt && !navigation && !binding.shift) {
        return Some(
            "Command, Control, and Alt shortcuts are reserved for the system. Use a single key, Shift combination, or Alt+Left/Right."
                .to_owned(),
        );
    }
    if matches!(binding.key.as_bytes(), [b'0'..=b'9']) && !binding.shift && !binding.alt {
        return Some("Number keys are reserved for account filters.".to_owned());
    }
    if binding.prefix.is_none()
        && binding.key == "t"
        && !binding.shift
        && !binding.alt
        && action != InteractionAction::Teach
    {
        return Some("T is reserved as the Teach sorting alias.".to_owned());
    }
    for other in InteractionAction::ALL {
        if other == action {
            continue;
        }
        let other_binding = prefs.shortcut(other).canonical();
        let exact_match = binding == other_binding;
        let single_shadows_prefix = binding.prefix.is_none()
            && !binding.shift
            && !binding.alt
            && other_binding.prefix.as_deref() == Some(binding.key.as_str());
        let prefix_shadows_single = binding.prefix.is_some()
            && other_binding.prefix.is_none()
            && !other_binding.shift
            && !other_binding.alt
            && binding.prefix.as_deref() == Some(other_binding.key.as_str());
        if exact_match || single_shadows_prefix || prefix_shadows_single {
            return Some(format!("Already used for {}.", other.label()));
        }
    }
    None
}

pub fn interaction_file(preference: &Path) -> PathBuf {
    preference.with_file_name("interaction-prefs.json")
}

pub fn load_interaction(preference: Option<&Path>) -> InteractionPreferences {
    preference
        .and_then(|path| fs::read_to_string(interaction_file(path)).ok())
        .map(|text| InteractionPreferences::parse_json(&text))
        .unwrap_or_default()
}

/// Atomically persists interaction preferences beside the profile's preferences.
pub fn save_interaction(preference: &Path, prefs: &InteractionPreferences) -> io::Result<()> {
    let payload = prefs
        .serialize_json()
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let target = interaction_file(preference);
    if let Some(directory) = target.parent() {
        fs::create_dir_all(directory)?;
    }
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let staged = target.with_file_name(format!(
        "interaction-prefs.{}.{}.tmp",
        std::process::id(),
        counter
    ));
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write_result = (|| -> io::Result<()> {
        let mut file = options.open(&staged)?;
        file.write_all(payload.as_bytes())?;
        file.flush()?;
        fs::rename(&staged, &target)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    write_result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_grouped_completely() {
        let prefs = InteractionPreferences::default();
        assert_eq!(prefs.opening, OpeningMode::Double);
        assert!(prefs.mouse_history);
        assert!(prefs.touch_navigation);
        assert!(prefs.mail_gestures);
        let grouped_count: usize = ShortcutGroup::ALL
            .into_iter()
            .map(|group| group.actions().count())
            .sum();
        assert_eq!(grouped_count, InteractionAction::ALL.len());
        for action in InteractionAction::ALL {
            assert_eq!(
                validate_shortcut(action, prefs.shortcut(action), &prefs),
                None,
                "default shortcut for {} must be valid",
                action.id()
            );
        }
        assert_eq!(prefs.shortcut_label(InteractionAction::Next), "J");
        assert_eq!(prefs.shortcut_label(InteractionAction::Back), "Alt+Left");
        assert_eq!(
            prefs.shortcut_label(InteractionAction::GoInbox),
            "G then I"
        );
        assert_eq!(prefs.shortcut_label(InteractionAction::Unread), "Shift+U");
    }

    #[test]
    fn rejects_reserved_keys_modifiers_and_conflicts() {
        let prefs = InteractionPreferences::default();
        let rejected = [
            Shortcut::key("k"),
            Shortcut::key("Escape"),
            Shortcut::key("Tab"),
            Shortcut::key("Backspace"),
            Shortcut::key("Delete"),
            Shortcut::key("0"),
            Shortcut::key("9"),
            Shortcut::key("+"),
            Shortcut::key("-"),
            Shortcut::key("t"),
            Shortcut::key("g"), // collides with G then I sequence prefix
            Shortcut::sequence("c", "x"), // collides with C (Compose)
            Shortcut::sequence("t", "x"), // T reserved as Teach alias
            Shortcut {
                key: "c".to_owned(),
                prefix: None,
                ctrl: true,
                meta: false,
                alt: false,
                shift: false,
            },
            Shortcut {
                key: "v".to_owned(),
                prefix: None,
                ctrl: false,
                meta: true,
                alt: false,
                shift: false,
            },
            Shortcut::alt("j"),
            Shortcut {
                key: "1".to_owned(),
                prefix: Some("z".to_owned()),
                ctrl: false,
                meta: false,
                alt: false,
                shift: false,
            },
        ];
        for candidate in rejected {
            assert!(
                validate_shortcut(InteractionAction::Next, &candidate, &prefs).is_some(),
                "expected rejection for {candidate:?}"
            );
        }
        assert_eq!(
            validate_shortcut(InteractionAction::Next, &Shortcut::shift("x"), &prefs),
            None
        );
        assert_eq!(
            validate_shortcut(
                InteractionAction::Next,
                &Shortcut::sequence("z", "x"),
                &prefs
            ),
            None
        );
    }

    #[test]
    fn matching_supports_defaults_aliases_sequences_and_macos_history() {
        let mut prefs = InteractionPreferences::default();
        assert!(prefs.matches_shortcut(
            &Shortcut::key("Enter"),
            InteractionAction::Open,
            None,
            false
        ));
        assert!(prefs.matches_shortcut(
            &Shortcut::key("t"),
            InteractionAction::Teach,
            None,
            false
        ));
        assert!(prefs.matches_shortcut(
            &Shortcut::key("i"),
            InteractionAction::GoInbox,
            Some("g"),
            false
        ));
        assert!(!prefs.matches_shortcut(
            &Shortcut::key("i"),
            InteractionAction::GoInbox,
            None,
            false
        ));
        let cmd_left_bracket = Shortcut {
            key: "[".to_owned(),
            prefix: None,
            ctrl: false,
            meta: true,
            alt: false,
            shift: false,
        };
        assert!(prefs.matches_shortcut(
            &cmd_left_bracket,
            InteractionAction::Back,
            None,
            true
        ));
        assert!(!prefs.matches_shortcut(
            &cmd_left_bracket,
            InteractionAction::Back,
            None,
            false
        ));

        prefs
            .set_shortcut(InteractionAction::GoInbox, Shortcut::sequence("z", "x"))
            .unwrap();
        assert!(prefs.has_sequence_prefix("z"));
        assert!(prefs.matches_shortcut(
            &Shortcut::key("x"),
            InteractionAction::GoInbox,
            Some("z"),
            false
        ));
    }

    #[test]
    fn persistence_round_trips_and_recovers_from_invalid_input() {
        let dir = tempfile::tempdir().unwrap();
        let pref_path = dir.path().join("image-pref");

        let mut prefs = InteractionPreferences::default();
        prefs.opening = OpeningMode::Single;
        prefs.mouse_history = false;
        prefs.touch_navigation = false;
        prefs.mail_gestures = false;
        prefs
            .set_shortcut(InteractionAction::Next, Shortcut::shift("x"))
            .unwrap();
        prefs
            .set_shortcut(InteractionAction::GoInbox, Shortcut::sequence("z", "q"))
            .unwrap();

        save_interaction(&pref_path, &prefs).unwrap();
        let loaded = load_interaction(Some(&pref_path));
        assert_eq!(loaded, prefs);

        // Corrupted JSON falls back to defaults.
        assert_eq!(
            InteractionPreferences::parse_json("not json"),
            InteractionPreferences::default()
        );
        // Conflicting shortcuts in stored JSON reset shortcuts to defaults while keeping flags.
        let conflicted = r#"{"opening":"single","shortcuts":{"next":{"key":"k"},"previous":{"key":"k"}}}"#;
        let recovered = InteractionPreferences::parse_json(conflicted);
        assert_eq!(recovered.opening, OpeningMode::Single);
        assert_eq!(
            recovered.shortcut(InteractionAction::Next),
            &InteractionAction::Next.default_shortcut()
        );
    }

    #[test]
    fn keystroke_conversion_normalizes_arrows_and_shifted_symbols() {
        let question = Shortcut::from_keystroke("/", Some("?"), false, false, false, true);
        assert_eq!(question, Shortcut::key("?"));
        assert_eq!(question.label(), "?");

        let shift_x = Shortcut::from_keystroke("x", Some("X"), false, false, false, true);
        assert_eq!(shift_x, Shortcut::shift("x"));
        assert_eq!(shift_x.label(), "Shift+X");

        let alt_left = Shortcut::from_keystroke("left", None, false, false, true, false);
        assert_eq!(alt_left, Shortcut::alt("ArrowLeft"));
        assert_eq!(alt_left.label(), "Alt+Left");
    }

    #[test]
    fn reset_defaults_restores_all_toggles_and_shortcuts() {
        let mut prefs = InteractionPreferences::default();
        prefs.opening = OpeningMode::Single;
        prefs.mouse_history = false;
        prefs.touch_navigation = false;
        prefs.mail_gestures = false;
        prefs
            .set_shortcut(InteractionAction::Done, Shortcut::sequence("w", "d"))
            .unwrap();
        assert_ne!(prefs, InteractionPreferences::default());

        prefs = InteractionPreferences::default();
        assert_eq!(prefs.opening, OpeningMode::Double);
        assert!(prefs.mouse_history);
        assert!(prefs.touch_navigation);
        assert!(prefs.mail_gestures);
        assert_eq!(
            prefs.shortcut(InteractionAction::Done),
            &InteractionAction::Done.default_shortcut()
        );
    }
}
