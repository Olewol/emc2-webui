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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NotificationScope {
    Important,
    All,
}

impl NotificationScope {
    fn id(self) -> &'static str {
        match self {
            Self::Important => "important",
            Self::All => "all",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NotificationPrefs {
    pub enabled: bool,
    pub scope: NotificationScope,
    pub show_preview: bool,
}

impl Default for NotificationPrefs {
    fn default() -> Self {
        Self {
            enabled: true,
            scope: NotificationScope::Important,
            show_preview: true,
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

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SidebarLayout {
    pub open: bool,
    folded: [bool; 3],
    pub notifications: NotificationPrefs,
    pub appearance: AppearancePrefs,
}

impl Default for SidebarLayout {
    fn default() -> Self {
        Self {
            open: true,
            folded: [false; 3],
            notifications: NotificationPrefs::default(),
            appearance: AppearancePrefs::default(),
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
            } else if line == "notifications off" {
                layout.notifications.enabled = false;
            } else if line == "notifications scope all" {
                layout.notifications.scope = NotificationScope::All;
            } else if line == "notifications scope important" {
                layout.notifications.scope = NotificationScope::Important;
            } else if line == "notifications preview off" {
                layout.notifications.show_preview = false;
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
        if !self.notifications.enabled {
            lines.push("notifications off".to_owned());
        }
        if self.notifications.scope != NotificationScope::Important {
            lines.push(format!(
                "notifications scope {}",
                self.notifications.scope.id()
            ));
        }
        if !self.notifications.show_preview {
            lines.push("notifications preview off".to_owned());
        }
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
        layout.notifications.enabled = false;
        layout.notifications.scope = NotificationScope::All;
        layout.notifications.show_preview = false;
        let text = layout.serialize();
        assert_eq!(
            text,
            "notifications off\nnotifications scope all\nnotifications preview off"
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
}
