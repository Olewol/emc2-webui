//! The sidebar's saved shape: whether it is shown and which headings are folded.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Heading {
    Workspace,
    Mail,
    Accounts,
}

impl Heading {
    pub const ALL: [Self; 3] = [Self::Workspace, Self::Mail, Self::Accounts];

    fn id(self) -> &'static str {
        match self {
            Self::Workspace => "workspace",
            Self::Mail => "mail",
            Self::Accounts => "accounts",
        }
    }
}

/// Where in-app notices appear inside the window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticePosition {
    BottomRight,
    BottomCenter,
    TopRight,
}

impl NoticePosition {
    pub const ALL: [Self; 3] = [Self::BottomRight, Self::BottomCenter, Self::TopRight];

    pub fn id(self) -> &'static str {
        match self {
            Self::BottomRight => "bottom-right",
            Self::BottomCenter => "bottom-center",
            Self::TopRight => "top-right",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::BottomRight => "Bottom right",
            Self::BottomCenter => "Bottom center",
            Self::TopRight => "Top right",
        }
    }
}

/// How long an in-app notice stays visible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NoticeDuration {
    Short,
    Medium,
    Long,
    UntilDismissed,
}

impl NoticeDuration {
    pub const ALL: [Self; 4] = [Self::Short, Self::Medium, Self::Long, Self::UntilDismissed];

    /// Milliseconds, with 0 meaning the notice stays until dismissed.
    pub fn millis(self) -> u32 {
        match self {
            Self::Short => 3000,
            Self::Medium => 6000,
            Self::Long => 10000,
            Self::UntilDismissed => 0,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Short => "3 seconds",
            Self::Medium => "6 seconds",
            Self::Long => "10 seconds",
            Self::UntilDismissed => "Until dismissed",
        }
    }
}

/// Sound played for new mail.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotificationSound {
    System,
    Off,
    Custom,
}

impl NotificationSound {
    pub const ALL: [Self; 3] = [Self::System, Self::Off, Self::Custom];

    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Off => "off",
            Self::Custom => "custom",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System default",
            Self::Off => "Off",
            Self::Custom => "Custom audio",
        }
    }
}

/// Local delivery and appearance preferences, applied after each account's policy.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotificationPrefs {
    pub new_mail: bool,
    pub confirmations: bool,
    pub position: NoticePosition,
    pub duration: NoticeDuration,
    pub desktop: bool,
    pub sender: bool,
    pub subject: bool,
    pub preview: bool,
    pub open_mail: bool,
    pub sound: NotificationSound,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            new_mail: true,
            confirmations: true,
            position: NoticePosition::BottomRight,
            duration: NoticeDuration::Medium,
            desktop: true,
            sender: false,
            subject: false,
            preview: false,
            open_mail: true,
            sound: NotificationSound::System,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AppearanceMode {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    pub const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    pub fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "system" => Some(Self::System),
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            _ => None,
        }
    }

    pub fn resolve_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Light => false,
            Self::Dark => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemePreset {
    Lumen,
    #[default]
    Graphite,
    Midnight,
    Forest,
}

impl ThemePreset {
    pub const ALL: [Self; 4] = [Self::Lumen, Self::Graphite, Self::Midnight, Self::Forest];

    pub fn id(self) -> &'static str {
        match self {
            Self::Lumen => "lumen",
            Self::Graphite => "graphite",
            Self::Midnight => "midnight",
            Self::Forest => "forest",
        }
    }

    pub fn label(self, dark: bool) -> &'static str {
        match self {
            Self::Lumen => {
                if dark {
                    "Mass"
                } else {
                    "Lumen"
                }
            }
            Self::Graphite => "Graphite",
            Self::Midnight => "Midnight",
            Self::Forest => "Forest",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "lumen" | "mass" | "black" => Some(Self::Lumen),
            "graphite" => Some(Self::Graphite),
            "midnight" => Some(Self::Midnight),
            "forest" => Some(Self::Forest),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Lumen => 0,
            Self::Graphite => 1,
            Self::Midnight => 2,
            Self::Forest => 3,
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AccentColor {
    Energy,
    #[default]
    Blue,
    Purple,
    Pink,
    Orange,
    Green,
    Graphite,
}

impl AccentColor {
    pub const ALL: [Self; 7] = [
        Self::Energy,
        Self::Blue,
        Self::Purple,
        Self::Pink,
        Self::Orange,
        Self::Green,
        Self::Graphite,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Self::Energy => "energy",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Pink => "pink",
            Self::Orange => "orange",
            Self::Green => "green",
            Self::Graphite => "graphite",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Energy => "Energy",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
            Self::Pink => "Pink",
            Self::Orange => "Orange",
            Self::Green => "Green",
            Self::Graphite => "Graphite",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "energy" => Some(Self::Energy),
            "blue" => Some(Self::Blue),
            "purple" => Some(Self::Purple),
            "pink" => Some(Self::Pink),
            "orange" => Some(Self::Orange),
            "green" => Some(Self::Green),
            "graphite" => Some(Self::Graphite),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Energy => 0,
            Self::Blue => 1,
            Self::Purple => 2,
            Self::Pink => 3,
            Self::Orange => 4,
            Self::Green => 5,
            Self::Graphite => 6,
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WindowTransparency {
    #[default]
    Off,
    Subtle,
    Glass,
}

impl WindowTransparency {
    pub const ALL: [Self; 3] = [Self::Off, Self::Subtle, Self::Glass];
    pub const MACOS: [Self; 2] = [Self::Off, Self::Glass];

    pub fn choices(is_macos: bool) -> &'static [Self] {
        if is_macos { &Self::MACOS } else { &Self::ALL }
    }

    pub fn id(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Subtle => "subtle",
            Self::Glass => "glass",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Subtle => "Subtle",
            Self::Glass => "Glass",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "off" | "none" => Some(Self::Off),
            "subtle" | "mica" => Some(Self::Subtle),
            "glass" | "acrylic" => Some(Self::Glass),
            _ => None,
        }
    }

    pub fn index(self) -> usize {
        match self {
            Self::Off => 0,
            Self::Subtle => 1,
            Self::Glass => 2,
        }
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or_default()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ReadingPane {
    #[default]
    SideBySide,
    FullWidth,
}

impl ReadingPane {
    pub const ALL: [Self; 2] = [Self::SideBySide, Self::FullWidth];

    pub fn id(self) -> &'static str {
        match self {
            Self::SideBySide => "split",
            Self::FullWidth => "full",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SideBySide => "Side by side",
            Self::FullWidth => "Full width",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "split" | "side_by_side" => Some(Self::SideBySide),
            "full" | "full_width" => Some(Self::FullWidth),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ReaderToolbarMode {
    #[default]
    Compact,
    ActionsOnly,
    TwoRows,
}

impl ReaderToolbarMode {
    pub const ALL: [Self; 3] = [Self::Compact, Self::ActionsOnly, Self::TwoRows];

    pub fn id(self) -> &'static str {
        match self {
            Self::Compact => "compact",
            Self::ActionsOnly => "actions",
            Self::TwoRows => "separate",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "One compact row",
            Self::ActionsOnly => "Actions only",
            Self::TwoRows => "Two rows",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "compact" => Some(Self::Compact),
            "actions" => Some(Self::ActionsOnly),
            "separate" | "two_rows" => Some(Self::TwoRows),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ViewportEdges {
    #[default]
    Inset,
    Flush,
}

impl ViewportEdges {
    pub const ALL: [Self; 2] = [Self::Inset, Self::Flush];

    pub fn id(self) -> &'static str {
        match self {
            Self::Inset => "inset",
            Self::Flush => "flush",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Inset => "Inset",
            Self::Flush => "Flush",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "inset" => Some(Self::Inset),
            "flush" => Some(Self::Flush),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

impl Density {
    pub const ALL: [Self; 2] = [Self::Comfortable, Self::Compact];

    pub fn id(self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Compact => "compact",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Comfortable => "Comfortable",
            Self::Compact => "Compact",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "comfortable" => Some(Self::Comfortable),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum WindowControlsStyle {
    MacOs,
    #[default]
    Windows,
}

impl WindowControlsStyle {
    pub const ALL: [Self; 2] = [Self::MacOs, Self::Windows];

    pub fn id(self) -> &'static str {
        match self {
            Self::MacOs => "mac",
            Self::Windows => "windows",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::MacOs => "macOS",
            Self::Windows => "Windows",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "mac" | "macos" => Some(Self::MacOs),
            "windows" => Some(Self::Windows),
            _ => None,
        }
    }
}

pub const DEFAULT_WINDOW_OPACITY: u8 = 100;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct AppearancePrefs {
    pub mode: AppearanceMode,
    pub theme: ThemePreset,
    pub accent: AccentColor,
    pub transparency: WindowTransparency,
    pub window_opacity: u8,
    pub reading_pane: ReadingPane,
    pub reader_toolbar: ReaderToolbarMode,
    pub viewport_edges: ViewportEdges,
    pub density: Density,
    pub window_controls: WindowControlsStyle,
    pub window_controls_right: bool,
}

impl Default for AppearancePrefs {
    fn default() -> Self {
        Self {
            mode: AppearanceMode::default(),
            theme: ThemePreset::default(),
            accent: AccentColor::default(),
            transparency: WindowTransparency::default(),
            window_opacity: DEFAULT_WINDOW_OPACITY,
            reading_pane: ReadingPane::default(),
            reader_toolbar: ReaderToolbarMode::default(),
            viewport_edges: ViewportEdges::default(),
            density: Density::default(),
            window_controls: WindowControlsStyle::default(),
            window_controls_right: true,
        }
    }
}

impl NotificationPrefs {
    fn switches(&mut self) -> [(&'static str, &mut bool, bool); 7] {
        let defaults = Self::default();
        [
            ("in-app", &mut self.new_mail, defaults.new_mail),
            (
                "confirmations",
                &mut self.confirmations,
                defaults.confirmations,
            ),
            ("desktop", &mut self.desktop, defaults.desktop),
            ("sender", &mut self.sender, defaults.sender),
            ("subject", &mut self.subject, defaults.subject),
            ("preview", &mut self.preview, defaults.preview),
            ("open-mail", &mut self.open_mail, defaults.open_mail),
        ]
    }

    /// Applies one saved `notifications …` value, ignoring unknown keys and values.
    fn apply(&mut self, setting: &str) {
        let Some((key, value)) = setting.split_once(' ') else {
            // Earlier GPUI builds saved `notifications off` for the desktop switch.
            if setting == "off" {
                self.desktop = false;
            }
            return;
        };
        match key {
            "position" => {
                if let Some(position) = NoticePosition::ALL.into_iter().find(|p| p.id() == value) {
                    self.position = position;
                }
            }
            "duration" => {
                if let Some(duration) = NoticeDuration::ALL
                    .into_iter()
                    .find(|d| d.millis().to_string() == value)
                {
                    self.duration = duration;
                }
            }
            "sound" => {
                if let Some(sound) = NotificationSound::ALL.into_iter().find(|s| s.id() == value) {
                    self.sound = sound;
                }
            }
            _ => {
                let on = match value {
                    "on" => true,
                    "off" => false,
                    _ => return,
                };
                if let Some((_, target, _)) = self
                    .switches()
                    .into_iter()
                    .find(|(name, _, _)| *name == key)
                {
                    *target = on;
                }
            }
        }
    }

    fn lines(mut self) -> Vec<String> {
        let defaults = Self::default();
        let mut lines: Vec<String> = self
            .switches()
            .into_iter()
            .filter(|(_, value, default)| **value != *default)
            .map(|(name, value, _)| {
                format!("notifications {name} {}", if *value { "on" } else { "off" })
            })
            .collect();
        if self.position != defaults.position {
            lines.push(format!("notifications position {}", self.position.id()));
        }
        if self.duration != defaults.duration {
            lines.push(format!("notifications duration {}", self.duration.millis()));
        }
        if self.sound != defaults.sound {
            lines.push(format!("notifications sound {}", self.sound.id()));
        }
        lines
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub enum StartupView {
    #[default]
    Attention,
    Inbox,
    Today,
    Saved(String),
}

impl StartupView {
    pub fn id(&self) -> String {
        match self {
            Self::Attention => "attention".to_owned(),
            Self::Inbox => "inbox".to_owned(),
            Self::Today => "today".to_owned(),
            Self::Saved(id) => format!("saved {id}"),
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let trimmed = value.trim();
        match trimmed {
            "attention" => Some(Self::Attention),
            "inbox" => Some(Self::Inbox),
            "today" => Some(Self::Today),
            _ => trimmed
                .strip_prefix("saved ")
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(|id| Self::Saved(id.to_owned())),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct InboxPrefs {
    pub startup: StartupView,
    pub pinned_views: Vec<String>,
    pub excluded_accounts: Vec<String>,
}

impl InboxPrefs {
    pub fn is_pinned(&self, view_id: &str) -> bool {
        self.pinned_views.iter().any(|id| id == view_id)
    }

    pub fn set_pinned(&mut self, view_id: &str, pinned: bool) {
        if pinned {
            if !self.is_pinned(view_id) {
                self.pinned_views.push(view_id.to_owned());
            }
        } else {
            self.pinned_views.retain(|id| id != view_id);
        }
    }

    pub fn is_account_excluded(&self, account_id: &str) -> bool {
        self.excluded_accounts.iter().any(|id| id == account_id)
    }

    pub fn set_account_included(&mut self, account_id: &str, included: bool) {
        if included {
            self.excluded_accounts.retain(|id| id != account_id);
        } else if !self.is_account_excluded(account_id) {
            self.excluded_accounts.push(account_id.to_owned());
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SidebarLayout {
    pub open: bool,
    folded: [bool; 3],
    pub notifications: NotificationPrefs,
    pub appearance: AppearancePrefs,
    pub inbox: InboxPrefs,
}

impl Default for SidebarLayout {
    fn default() -> Self {
        Self {
            open: true,
            folded: [false; 3],
            notifications: NotificationPrefs::default(),
            appearance: AppearancePrefs::default(),
            inbox: InboxPrefs::default(),
        }
    }
}

impl SidebarLayout {
    /// Reads the saved layout; unknown lines are ignored so older files still load.
    pub fn parse(text: &str) -> Self {
        let mut layout = Self::default();
        for line in text.lines().map(str::trim) {
            if line == "closed" {
                layout.open = false;
            } else if let Some(id) = line.strip_prefix("folded ")
                && let Some(index) = Heading::ALL.iter().position(|heading| heading.id() == id)
            {
                layout.folded[index] = true;
            } else if let Some(setting) = line.strip_prefix("notifications ") {
                layout.notifications.apply(setting);
            } else if let Some(value) = line.strip_prefix("appearance mode ")
                && let Some(mode) = AppearanceMode::parse(value)
            {
                layout.appearance.mode = mode;
            } else if let Some(value) = line.strip_prefix("appearance theme ")
                && let Some(theme) = ThemePreset::parse(value)
            {
                layout.appearance.theme = theme;
            } else if let Some(value) = line.strip_prefix("appearance accent ")
                && let Some(accent) = AccentColor::parse(value)
            {
                layout.appearance.accent = accent;
            } else if let Some(value) = line.strip_prefix("appearance transparency ")
                && let Some(transparency) = WindowTransparency::parse(value)
            {
                layout.appearance.transparency = transparency;
            } else if let Some(value) = line.strip_prefix("appearance opacity ")
                && let Ok(opacity) = value.parse::<u8>()
            {
                layout.appearance.window_opacity = opacity.min(100);
            } else if let Some(value) = line.strip_prefix("appearance reading ")
                && let Some(reading_pane) = ReadingPane::parse(value)
            {
                layout.appearance.reading_pane = reading_pane;
            } else if let Some(value) = line.strip_prefix("appearance reader_toolbar ")
                && let Some(reader_toolbar) = ReaderToolbarMode::parse(value)
            {
                layout.appearance.reader_toolbar = reader_toolbar;
            } else if let Some(value) = line.strip_prefix("appearance viewport_edges ")
                && let Some(viewport_edges) = ViewportEdges::parse(value)
            {
                layout.appearance.viewport_edges = viewport_edges;
            } else if let Some(value) = line.strip_prefix("appearance density ")
                && let Some(density) = Density::parse(value)
            {
                layout.appearance.density = density;
            } else if let Some(value) = line.strip_prefix("appearance window_controls ")
                && let Some(style) = WindowControlsStyle::parse(value)
            {
                layout.appearance.window_controls = style;
            } else if let Some(value) = line.strip_prefix("appearance window_controls_side ") {
                match value {
                    "left" => layout.appearance.window_controls_right = false,
                    "right" => layout.appearance.window_controls_right = true,
                    _ => {}
                }
            } else if let Some(rest) = line.strip_prefix("inbox startup ")
                && let Some(startup) = StartupView::parse(rest)
            {
                layout.inbox.startup = startup;
            } else if let Some(id) = line.strip_prefix("inbox pinned ") {
                let id = id.trim();
                if !id.is_empty() {
                    layout.inbox.set_pinned(id, true);
                }
            } else if let Some(id) = line.strip_prefix("inbox excluded ") {
                let id = id.trim();
                if !id.is_empty() {
                    layout.inbox.set_account_included(id, false);
                }
            }
        }
        layout
    }

    pub fn serialize(&self) -> String {
        let mut lines = Vec::new();
        if !self.open {
            lines.push("closed".to_owned());
        }
        for heading in Heading::ALL {
            if self.folded(heading) {
                lines.push(format!("folded {}", heading.id()));
            }
        }
        lines.extend(self.notifications.lines());
        if self.appearance.mode != AppearanceMode::default() {
            lines.push(format!("appearance mode {}", self.appearance.mode.id()));
        }
        if self.appearance.theme != ThemePreset::default() {
            lines.push(format!("appearance theme {}", self.appearance.theme.id()));
        }
        if self.appearance.accent != AccentColor::default() {
            lines.push(format!("appearance accent {}", self.appearance.accent.id()));
        }
        if self.appearance.transparency != WindowTransparency::default() {
            lines.push(format!(
                "appearance transparency {}",
                self.appearance.transparency.id()
            ));
        }
        if self.appearance.window_opacity != DEFAULT_WINDOW_OPACITY {
            lines.push(format!(
                "appearance opacity {}",
                self.appearance.window_opacity.min(100)
            ));
        }
        if self.appearance.reading_pane != ReadingPane::default() {
            lines.push(format!(
                "appearance reading {}",
                self.appearance.reading_pane.id()
            ));
        }
        if self.appearance.reader_toolbar != ReaderToolbarMode::default() {
            lines.push(format!(
                "appearance reader_toolbar {}",
                self.appearance.reader_toolbar.id()
            ));
        }
        if self.appearance.viewport_edges != ViewportEdges::default() {
            lines.push(format!(
                "appearance viewport_edges {}",
                self.appearance.viewport_edges.id()
            ));
        }
        if self.appearance.density != Density::default() {
            lines.push(format!("appearance density {}", self.appearance.density.id()));
        }
        if self.appearance.window_controls != WindowControlsStyle::default() {
            lines.push(format!(
                "appearance window_controls {}",
                self.appearance.window_controls.id()
            ));
        }
        if !self.appearance.window_controls_right {
            lines.push("appearance window_controls_side left".to_owned());
        }
        if self.inbox.startup != StartupView::Attention {
            lines.push(format!("inbox startup {}", self.inbox.startup.id()));
        }
        for id in &self.inbox.pinned_views {
            lines.push(format!("inbox pinned {id}"));
        }
        for id in &self.inbox.excluded_accounts {
            lines.push(format!("inbox excluded {id}"));
        }
        lines.join("\n")
    }

    pub fn folded(&self, heading: Heading) -> bool {
        self.folded[heading as usize]
    }

    pub fn toggle_fold(&mut self, heading: Heading) {
        self.folded[heading as usize] ^= true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_layout_round_trips() {
        let mut layout = SidebarLayout::default();
        layout.open = false;
        layout.toggle_fold(Heading::Mail);
        layout.toggle_fold(Heading::Accounts);
        let text = layout.serialize();
        assert_eq!(text, "closed\nfolded mail\nfolded accounts");
        assert_eq!(SidebarLayout::parse(&text), layout);
    }

    #[test]
    fn unknown_or_empty_files_open_every_heading() {
        let layout = SidebarLayout::parse("folded later\nwide\n");
        assert!(layout.open);
        assert!(
            Heading::ALL
                .into_iter()
                .all(|heading| !layout.folded(heading))
        );
    }

    #[test]
    fn notification_preferences_round_trip() {
        let mut layout = SidebarLayout::default();
        layout.notifications = NotificationPrefs {
            new_mail: false,
            confirmations: false,
            position: NoticePosition::TopRight,
            duration: NoticeDuration::UntilDismissed,
            desktop: false,
            sender: true,
            subject: true,
            preview: true,
            open_mail: false,
            sound: NotificationSound::Custom,
        };
        let text = layout.serialize();
        assert_eq!(
            text,
            "notifications in-app off\nnotifications confirmations off\nnotifications desktop off\n\
             notifications sender on\nnotifications subject on\nnotifications preview on\n\
             notifications open-mail off\nnotifications position top-right\n\
             notifications duration 0\nnotifications sound custom"
        );
        assert_eq!(SidebarLayout::parse(&text), layout);
    }

    #[test]
    fn appearance_preferences_round_trip() {
        let mut layout = SidebarLayout::default();
        layout.appearance.mode = AppearanceMode::Dark;
        layout.appearance.theme = ThemePreset::Midnight;
        layout.appearance.accent = AccentColor::Energy;
        let text = layout.serialize();
        assert_eq!(
            text,
            "appearance mode dark\nappearance theme midnight\nappearance accent energy"
        );
        assert_eq!(SidebarLayout::parse(&text), layout);
    }

    #[test]
    fn appearance_parse_handles_legacy_theme_aliases_and_unknowns() {
        let layout = SidebarLayout::parse(
            "appearance mode light\nappearance theme black\nappearance accent green\nappearance mode bogus\nappearance theme unknown\nappearance accent neon",
        );
        assert_eq!(layout.appearance.mode, AppearanceMode::Light);
        assert_eq!(layout.appearance.theme, ThemePreset::Lumen);
        assert_eq!(layout.appearance.accent, AccentColor::Green);
    }

    #[test]
    fn appearance_mode_resolves_system_dark_preference() {
        assert!(!AppearanceMode::System.resolve_dark(false));
        assert!(AppearanceMode::System.resolve_dark(true));
        assert!(!AppearanceMode::Light.resolve_dark(true));
        assert!(AppearanceMode::Dark.resolve_dark(false));
    }

    #[test]
    fn appearance_window_layout_density_and_controls_round_trip() {
        let mut layout = SidebarLayout::default();
        layout.appearance.transparency = WindowTransparency::Glass;
        layout.appearance.window_opacity = 72;
        layout.appearance.reading_pane = ReadingPane::FullWidth;
        layout.appearance.reader_toolbar = ReaderToolbarMode::ActionsOnly;
        layout.appearance.viewport_edges = ViewportEdges::Flush;
        layout.appearance.density = Density::Compact;
        layout.appearance.window_controls = WindowControlsStyle::MacOs;
        layout.appearance.window_controls_right = false;
        let text = layout.serialize();
        assert_eq!(
            text,
            concat!(
                "appearance transparency glass\n",
                "appearance opacity 72\n",
                "appearance reading full\n",
                "appearance reader_toolbar actions\n",
                "appearance viewport_edges flush\n",
                "appearance density compact\n",
                "appearance window_controls mac\n",
                "appearance window_controls_side left"
            )
        );
        assert_eq!(SidebarLayout::parse(&text), layout);
    }

    #[test]
    fn appearance_parse_clamps_opacity_and_ignores_invalid_values() {
        let layout = SidebarLayout::parse(concat!(
            "appearance transparency mica\n",
            "appearance opacity 145\n",
            "appearance reading bogus\n",
            "appearance reader_toolbar separate\n",
            "appearance viewport_edges nope\n",
            "appearance density compact\n",
            "appearance window_controls unknown\n",
            "appearance window_controls_side center\n",
        ));
        assert_eq!(layout.appearance.transparency, WindowTransparency::Subtle);
        assert_eq!(layout.appearance.window_opacity, 100);
        assert_eq!(layout.appearance.reading_pane, ReadingPane::SideBySide);
        assert_eq!(layout.appearance.reader_toolbar, ReaderToolbarMode::TwoRows);
        assert_eq!(layout.appearance.viewport_edges, ViewportEdges::Inset);
        assert_eq!(layout.appearance.density, Density::Compact);
        assert_eq!(
            layout.appearance.window_controls,
            WindowControlsStyle::Windows
        );
        assert!(layout.appearance.window_controls_right);
    }

    #[test]
    fn transparency_choices_omit_subtle_on_macos() {
        assert_eq!(
            WindowTransparency::choices(true),
            &[WindowTransparency::Off, WindowTransparency::Glass]
        );
        assert_eq!(
            WindowTransparency::choices(false),
            &[
                WindowTransparency::Off,
                WindowTransparency::Subtle,
                WindowTransparency::Glass
            ]
        );
    }

    #[test]
    fn default_notification_preferences_write_nothing() {
        assert_eq!(SidebarLayout::default().serialize(), "");
        let mut layout = SidebarLayout::default();
        layout.notifications.duration = NoticeDuration::Short;
        layout.notifications.position = NoticePosition::BottomCenter;
        layout.notifications.sound = NotificationSound::Off;
        let text = layout.serialize();
        assert_eq!(
            text,
            "notifications position bottom-center\nnotifications duration 3000\nnotifications sound off"
        );
        assert_eq!(SidebarLayout::parse(&text), layout);
    }

    #[test]
    fn earlier_notification_lines_and_bad_values_are_tolerated() {
        let layout = SidebarLayout::parse(
            "notifications off\nnotifications scope all\nnotifications preview off\n\
             notifications duration 4500\nnotifications sound loud\nnotifications sender maybe",
        );
        let expected = NotificationPrefs {
            desktop: false,
            ..NotificationPrefs::default()
        };
        assert_eq!(layout.notifications, expected);
    }

    #[test]
    fn inbox_preferences_round_trip() {
        let mut layout = SidebarLayout::default();
        layout.inbox.startup = StartupView::Saved("view-1".to_owned());
        layout.inbox.set_pinned("view-1", true);
        layout.inbox.set_pinned("view-2", true);
        layout.inbox.set_pinned("view-1", true);
        layout.inbox.set_account_included("acc-1", false);
        layout.inbox.set_account_included("acc-1", false);
        let text = layout.serialize();
        assert_eq!(
            text,
            "inbox startup saved view-1\ninbox pinned view-1\ninbox pinned view-2\ninbox excluded acc-1"
        );
        assert_eq!(SidebarLayout::parse(&text), layout);

        layout.inbox.set_pinned("view-1", false);
        layout.inbox.set_account_included("acc-1", true);
        layout.inbox.startup = StartupView::Today;
        assert_eq!(
            SidebarLayout::parse(&layout.serialize()),
            layout
        );
    }
}
