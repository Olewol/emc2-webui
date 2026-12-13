//! Custom theme palettes, `.emc2-theme.json` import/export, and local library persistence.

use std::{
    collections::{HashSet, hash_map::RandomState},
    fs,
    hash::{BuildHasher, Hasher},
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

pub const MAX_CUSTOM_THEMES: usize = 32;
pub const MAX_THEME_FILE_BYTES: usize = 64 * 1024;
pub const MAX_THEME_NAME_LEN: usize = 48;

const THEME_FILE_FORMAT: &str = "emc2-theme";
const THEME_FILE_VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeScheme {
    Dark,
    Light,
}

impl ThemeScheme {
    pub const ALL: [Self; 2] = [Self::Dark, Self::Light];

    pub fn id(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn from_dark(dark: bool) -> Self {
        if dark { Self::Dark } else { Self::Light }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PaletteField {
    Canvas,
    Accent,
    Surface,
    Raised,
    Text,
    SecondaryText,
    MutedText,
    Link,
    Border,
    Reason,
    Danger,
    Veil,
}

impl PaletteField {
    pub const ALL: [Self; 12] = [
        Self::Canvas,
        Self::Accent,
        Self::Surface,
        Self::Raised,
        Self::Text,
        Self::SecondaryText,
        Self::MutedText,
        Self::Link,
        Self::Border,
        Self::Reason,
        Self::Danger,
        Self::Veil,
    ];

    pub const BASIC: [Self; 2] = [Self::Canvas, Self::Accent];

    pub fn id(self) -> &'static str {
        match self {
            Self::Canvas => "canvas",
            Self::Accent => "accent",
            Self::Surface => "surface",
            Self::Raised => "raised",
            Self::Text => "text",
            Self::SecondaryText => "secondaryText",
            Self::MutedText => "mutedText",
            Self::Link => "link",
            Self::Border => "border",
            Self::Reason => "reason",
            Self::Danger => "danger",
            Self::Veil => "veil",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Canvas => "Background",
            Self::Accent => "Accent",
            Self::Surface => "Mail and settings",
            Self::Raised => "Menus and controls",
            Self::Text => "Primary text",
            Self::SecondaryText => "Secondary text",
            Self::MutedText => "Muted text",
            Self::Link => "Links",
            Self::Border => "Borders",
            Self::Reason => "Sorting reasons",
            Self::Danger => "Errors and destructive actions",
            Self::Veil => "Privacy bars",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustomPalette {
    pub canvas: String,
    pub surface: String,
    pub raised: String,
    pub text: String,
    pub secondary_text: String,
    pub muted_text: String,
    pub accent: String,
    pub link: String,
    pub border: String,
    pub danger: String,
    pub reason: String,
    pub veil: String,
}

impl CustomPalette {
    pub fn get(&self, field: PaletteField) -> &str {
        match field {
            PaletteField::Canvas => &self.canvas,
            PaletteField::Accent => &self.accent,
            PaletteField::Surface => &self.surface,
            PaletteField::Raised => &self.raised,
            PaletteField::Text => &self.text,
            PaletteField::SecondaryText => &self.secondary_text,
            PaletteField::MutedText => &self.muted_text,
            PaletteField::Link => &self.link,
            PaletteField::Border => &self.border,
            PaletteField::Reason => &self.reason,
            PaletteField::Danger => &self.danger,
            PaletteField::Veil => &self.veil,
        }
    }

    pub fn set(&mut self, field: PaletteField, value: String) {
        match field {
            PaletteField::Canvas => self.canvas = value,
            PaletteField::Accent => self.accent = value,
            PaletteField::Surface => self.surface = value,
            PaletteField::Raised => self.raised = value,
            PaletteField::Text => self.text = value,
            PaletteField::SecondaryText => self.secondary_text = value,
            PaletteField::MutedText => self.muted_text = value,
            PaletteField::Link => self.link = value,
            PaletteField::Border => self.border = value,
            PaletteField::Reason => self.reason = value,
            PaletteField::Danger => self.danger = value,
            PaletteField::Veil => self.veil = value,
        }
    }

    pub fn normalized(&self) -> Option<Self> {
        Some(Self {
            canvas: normalize_hex_color(&self.canvas)?,
            surface: normalize_hex_color(&self.surface)?,
            raised: normalize_hex_color(&self.raised)?,
            text: normalize_hex_color(&self.text)?,
            secondary_text: normalize_hex_color(&self.secondary_text)?,
            muted_text: normalize_hex_color(&self.muted_text)?,
            accent: normalize_hex_color(&self.accent)?,
            link: normalize_hex_color(&self.link)?,
            border: normalize_hex_color(&self.border)?,
            danger: normalize_hex_color(&self.danger)?,
            reason: normalize_hex_color(&self.reason)?,
            veil: normalize_hex_color(&self.veil)?,
        })
    }

    pub fn color_u32(&self, field: PaletteField) -> u32 {
        parse_hex_u32(self.get(field)).unwrap_or(0)
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomThemePalettes {
    pub dark: CustomPalette,
    pub light: CustomPalette,
}

impl CustomThemePalettes {
    pub fn for_scheme(&self, scheme: ThemeScheme) -> &CustomPalette {
        match scheme {
            ThemeScheme::Dark => &self.dark,
            ThemeScheme::Light => &self.light,
        }
    }

    pub fn for_scheme_mut(&mut self, scheme: ThemeScheme) -> &mut CustomPalette {
        match scheme {
            ThemeScheme::Dark => &mut self.dark,
            ThemeScheme::Light => &mut self.light,
        }
    }

    pub fn normalized(&self) -> Option<Self> {
        Some(Self {
            dark: self.dark.normalized()?,
            light: self.light.normalized()?,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    pub palettes: CustomThemePalettes,
}

impl CustomTheme {
    pub fn validated(&self) -> Result<Self, String> {
        if !is_valid_custom_theme_id(&self.id) {
            return Err("Custom theme id must start with custom: followed by a UUID.".to_owned());
        }
        let name = validate_theme_name(&self.name)?;
        let palettes = self.palettes.normalized().ok_or_else(|| {
            "Every color must be a valid hex color (#RGB or #RRGGBB).".to_owned()
        })?;
        Ok(Self {
            id: self.id.clone(),
            name,
            palettes,
        })
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportedTheme {
    pub name: String,
    pub palettes: CustomThemePalettes,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFilePayload {
    format: String,
    version: u32,
    name: String,
    palettes: CustomThemePalettes,
}

#[derive(Clone, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomThemeLibrary {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_id: Option<String>,
    #[serde(default)]
    pub themes: Vec<CustomTheme>,
}

impl CustomThemeLibrary {
    pub fn parse_json(text: &str) -> Self {
        let Ok(raw) = serde_json::from_str::<Self>(text) else {
            return Self::default();
        };
        let mut seen = HashSet::new();
        let mut themes = Vec::new();
        for item in raw.themes {
            if themes.len() >= MAX_CUSTOM_THEMES {
                break;
            }
            if let Ok(valid) = item.validated()
                && seen.insert(valid.id.clone())
            {
                themes.push(valid);
            }
        }
        let active_id = raw
            .active_id
            .filter(|id| themes.iter().any(|theme| theme.id == *id));
        Self { active_id, themes }
    }

    pub fn serialize_json(&self) -> String {
        let mut out = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_owned());
        out.push('\n');
        out
    }

    pub fn is_full(&self) -> bool {
        self.themes.len() >= MAX_CUSTOM_THEMES
    }

    pub fn active_theme(&self) -> Option<&CustomTheme> {
        let id = self.active_id.as_deref()?;
        self.themes.iter().find(|theme| theme.id == id)
    }

    pub fn get(&self, id: &str) -> Option<&CustomTheme> {
        self.themes.iter().find(|theme| theme.id == id)
    }

    pub fn save_theme(&mut self, theme: CustomTheme) -> Result<CustomTheme, String> {
        let valid = theme.validated()?;
        let exists = self.themes.iter().any(|item| item.id == valid.id);
        if !exists && self.is_full() {
            return Err(
                "You can save up to 32 custom themes. Delete one before adding another.".to_owned(),
            );
        }
        let lower = valid.name.to_lowercase();
        if self
            .themes
            .iter()
            .any(|item| item.id != valid.id && item.name.to_lowercase() == lower)
        {
            return Err("A theme already has this name. Choose another name.".to_owned());
        }
        if let Some(existing) = self.themes.iter_mut().find(|item| item.id == valid.id) {
            *existing = valid.clone();
        } else {
            self.themes.push(valid.clone());
        }
        self.active_id = Some(valid.id.clone());
        Ok(valid)
    }

    pub fn delete_theme(&mut self, id: &str) -> bool {
        let before = self.themes.len();
        self.themes.retain(|item| item.id != id);
        if self.active_id.as_deref() == Some(id) {
            self.active_id = None;
        }
        self.themes.len() != before
    }

    pub fn create_draft(
        &self,
        source: Option<&CustomTheme>,
        dark_canvas: u32,
        dark_accent: u32,
        light_canvas: u32,
        light_accent: u32,
    ) -> CustomTheme {
        let base_name = match source {
            Some(existing) => format!("{} copy", truncate_chars(&existing.name, 43)),
            None => "My theme".to_owned(),
        };
        let palettes = match source {
            Some(existing) => existing.palettes.clone(),
            None => CustomThemePalettes {
                dark: generate_palette(
                    &format_hex_u32(dark_canvas),
                    &format_hex_u32(dark_accent),
                    ThemeScheme::Dark,
                )
                .expect("built-in hex colors are valid"),
                light: generate_palette(
                    &format_hex_u32(light_canvas),
                    &format_hex_u32(light_accent),
                    ThemeScheme::Light,
                )
                .expect("built-in hex colors are valid"),
            },
        };
        CustomTheme {
            id: new_custom_theme_id(),
            name: unique_theme_name(&base_name, &self.themes),
            palettes,
        }
    }
}

pub fn normalize_hex_color(value: &str) -> Option<String> {
    let hex = value.strip_prefix('#')?;
    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    match hex.len() {
        3 => {
            let bytes = hex.as_bytes();
            let mut out = String::with_capacity(7);
            out.push('#');
            for &b in bytes {
                let ch = (b as char).to_ascii_lowercase();
                out.push(ch);
                out.push(ch);
            }
            Some(out)
        }
        6 => Some(format!("#{}", hex.to_ascii_lowercase())),
        _ => None,
    }
}

pub fn parse_hex_u32(value: &str) -> Option<u32> {
    let normalized = normalize_hex_color(value)?;
    u32::from_str_radix(&normalized[1..], 16).ok()
}

pub fn format_hex_u32(color: u32) -> String {
    format!("#{:06x}", color & 0x00ff_ffff)
}

pub fn is_valid_custom_theme_id(id: &str) -> bool {
    let Some(uuid) = id.strip_prefix("custom:") else {
        return false;
    };
    if uuid.len() != 36 {
        return false;
    }
    for (idx, b) in uuid.bytes().enumerate() {
        if matches!(idx, 8 | 13 | 18 | 23) {
            if b != b'-' {
                return false;
            }
        } else if !b.is_ascii_hexdigit() {
            return false;
        }
    }
    true
}

pub fn new_custom_theme_id() -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let mut h1 = RandomState::new().build_hasher();
    h1.write_u128(nanos);
    h1.write_u64(seq);
    let a = h1.finish();
    let mut h2 = RandomState::new().build_hasher();
    h2.write_u64(a.rotate_left(17));
    h2.write_u64(seq.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let b = h2.finish();

    let mut bytes = [0u8; 16];
    bytes[..8].copy_from_slice(&a.to_le_bytes());
    bytes[8..].copy_from_slice(&b.to_le_bytes());
    // RFC 4122 version 4 & variant 1 bits.
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    format!(
        "custom:{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0],
        bytes[1],
        bytes[2],
        bytes[3],
        bytes[4],
        bytes[5],
        bytes[6],
        bytes[7],
        bytes[8],
        bytes[9],
        bytes[10],
        bytes[11],
        bytes[12],
        bytes[13],
        bytes[14],
        bytes[15],
    )
}

pub fn validate_theme_name(name: &str) -> Result<String, String> {
    let trimmed = name.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > MAX_THEME_NAME_LEN {
        return Err("Enter a name of 1 to 48 characters.".to_owned());
    }
    Ok(trimmed.to_owned())
}

fn truncate_chars(text: &str, max_chars: usize) -> &str {
    match text.char_indices().nth(max_chars) {
        Some((idx, _)) => &text[..idx],
        None => text,
    }
}

pub fn unique_theme_name(name: &str, themes: &[CustomTheme]) -> String {
    let existing: HashSet<String> = themes.iter().map(|t| t.name.to_lowercase()).collect();
    let mut candidate = truncate_chars(name, MAX_THEME_NAME_LEN).to_owned();
    let mut copy = 2usize;
    while existing.contains(&candidate.to_lowercase()) {
        let suffix = format!(" ({copy})");
        let prefix_max = MAX_THEME_NAME_LEN.saturating_sub(suffix.chars().count());
        candidate = format!("{}{suffix}", truncate_chars(name, prefix_max));
        copy += 1;
    }
    candidate
}

pub fn export_filename(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = true;
    for ch in name.to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    let stem = if slug.is_empty() { "theme" } else { slug };
    format!("{stem}.emc2-theme.json")
}

pub fn parse_theme_file(text: &str) -> Result<ImportedTheme, String> {
    if text.len() > MAX_THEME_FILE_BYTES {
        return Err("Theme files must be 64 KB or smaller.".to_owned());
    }
    let raw: serde_json::Value =
        serde_json::from_str(text).map_err(|_| "Choose a valid JSON theme file.".to_owned())?;
    let format_error = || {
        "Use an Emc² version 1 theme with a name, light and dark palettes, and hex colors (#RGB or #RRGGBB)."
            .to_owned()
    };
    let payload: ThemeFilePayload = serde_json::from_value(raw).map_err(|_| format_error())?;
    if payload.format != THEME_FILE_FORMAT || payload.version != THEME_FILE_VERSION {
        return Err(format_error());
    }
    let name = validate_theme_name(&payload.name).map_err(|_| format_error())?;
    let palettes = payload.palettes.normalized().ok_or_else(format_error)?;
    Ok(ImportedTheme { name, palettes })
}

pub fn serialize_theme_file(theme: &CustomTheme) -> String {
    let palettes = theme
        .palettes
        .normalized()
        .unwrap_or_else(|| theme.palettes.clone());
    let payload = ThemeFilePayload {
        format: THEME_FILE_FORMAT.to_owned(),
        version: THEME_FILE_VERSION,
        name: theme.name.trim().to_owned(),
        palettes,
    };
    let mut json = serde_json::to_string_pretty(&payload).expect("theme payload serializes");
    json.push('\n');
    json
}

pub fn validate_custom_themes(themes: &[CustomTheme]) -> Result<(), String> {
    if themes.len() > MAX_CUSTOM_THEMES {
        return Err(format!(
            "You can save up to {MAX_CUSTOM_THEMES} custom themes."
        ));
    }
    let mut ids = HashSet::with_capacity(themes.len());
    for theme in themes {
        theme.validated()?;
        if !ids.insert(theme.id.as_str()) {
            return Err("Custom theme ids must be unique.".to_owned());
        }
    }
    Ok(())
}

fn mix_u32(first: u32, second: u32, amount: f64) -> u32 {
    let channel = |shift: u32| -> u32 {
        let a = ((first >> shift) & 0xff) as f64;
        let b = ((second >> shift) & 0xff) as f64;
        (a * (1.0 - amount) + b * amount).round().clamp(0.0, 255.0) as u32
    };
    (channel(16) << 16) | (channel(8) << 8) | channel(0)
}

fn mix_hex(first: &str, second: &str, amount: f64) -> String {
    let a = parse_hex_u32(first).unwrap_or(0);
    let b = parse_hex_u32(second).unwrap_or(0);
    format_hex_u32(mix_u32(a, b, amount))
}

pub fn luminance_u32(color: u32) -> f64 {
    let channel = |shift: u32| -> f64 {
        let v = ((color >> shift) & 0xff) as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    channel(16) * 0.2126 + channel(8) * 0.7152 + channel(0) * 0.0722
}

pub fn contrast_ratio_u32(first: u32, second: u32) -> f64 {
    let l1 = luminance_u32(first);
    let l2 = luminance_u32(second);
    (l1.max(l2) + 0.05) / (l1.min(l2) + 0.05)
}

/// Writes a file via a sibling temporary file and rename so an interrupted
/// write never truncates or corrupts an existing saved library or theme export.
pub fn write_file_atomically(path: &Path, contents: &str) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("theme");
    let temp = path.with_file_name(format!(".{file_name}.tmp.{}.{counter}", std::process::id()));
    if let Err(err) = fs::write(&temp, contents) {
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&temp, path) {
        #[cfg(windows)]
        {
            let _ = fs::remove_file(path);
            if fs::rename(&temp, path).is_ok() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(&temp);
        return Err(err);
    }
    Ok(())
}

/// Generates a full 12-color custom palette from a background (`canvas`) and `accent` color.
pub fn generate_palette(canvas: &str, accent: &str, scheme: ThemeScheme) -> Option<CustomPalette> {
    let background = normalize_hex_color(canvas)?;
    let highlight = normalize_hex_color(accent)?;
    let surface = mix_hex(
        &background,
        "#ffffff",
        if scheme == ThemeScheme::Light {
            0.75
        } else {
            0.045
        },
    );
    let surface_lum = luminance_u32(parse_hex_u32(&surface)?);
    let dark_ink_lum = luminance_u32(0x1d1d1f);
    let light = (surface_lum + 0.05) / (dark_ink_lum + 0.05) > 1.05 / (surface_lum + 0.05);
    let text = if light { "#1d1d1f" } else { "#ffffff" };
    Some(CustomPalette {
        canvas: background,
        accent: highlight.clone(),
        surface: surface.clone(),
        raised: mix_hex(&surface, text, if light { 0.025 } else { 0.06 }),
        text: text.to_owned(),
        secondary_text: mix_hex(&surface, text, if light { 0.8 } else { 0.65 }),
        muted_text: mix_hex(&surface, text, if light { 0.65 } else { 0.55 }),
        link: mix_hex(&highlight, text, if light { 0.12 } else { 0.28 }),
        border: mix_hex(&surface, text, if light { 0.16 } else { 0.12 }),
        danger: if light { "#c93434" } else { "#f07c7c" }.to_owned(),
        reason: if light { "#a50685" } else { "#fcaec2" }.to_owned(),
        veil: mix_hex(&surface, text, if light { 0.2 } else { 0.1 }),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_theme() -> CustomTheme {
        CustomTheme {
            id: "custom:08c1f804-538d-4322-bdf4-8a1c070986d6".to_owned(),
            name: "Nightfall".to_owned(),
            palettes: CustomThemePalettes {
                dark: generate_palette("#1a1b26", "#7aa2f7", ThemeScheme::Dark).unwrap(),
                light: generate_palette("#eef0f8", "#3456bc", ThemeScheme::Light).unwrap(),
            },
        }
    }

    #[test]
    fn theme_files_round_trip_without_exporting_device_id() {
        let theme = sample_theme();
        let exported = serialize_theme_file(&theme);
        assert!(!exported.contains(&theme.id));
        let imported = parse_theme_file(&exported).unwrap();
        assert_eq!(imported.name, theme.name);
        assert_eq!(imported.palettes, theme.palettes);
        assert_eq!(normalize_hex_color("#AbC").as_deref(), Some("#aabbcc"));
        assert_eq!(theme.validated().unwrap().palettes.dark.canvas, "#1a1b26");
    }

    #[test]
    fn generated_text_remains_readable_on_bright_and_dark_backgrounds() {
        assert_eq!(
            generate_palette("#ffffff", "#7aa2f7", ThemeScheme::Dark)
                .unwrap()
                .text,
            "#1d1d1f"
        );
        assert_eq!(
            generate_palette("#000000", "#7aa2f7", ThemeScheme::Dark)
                .unwrap()
                .text,
            "#ffffff"
        );
        assert_eq!(
            generate_palette("#000000", "#3456bc", ThemeScheme::Light)
                .unwrap()
                .text,
            "#1d1d1f"
        );
    }

    #[test]
    fn import_rejects_invalid_formats_active_css_and_oversized_input() {
        let theme = sample_theme();
        let base: serde_json::Value = serde_json::from_str(&serialize_theme_file(&theme)).unwrap();

        let mut bad_version = base.clone();
        bad_version["version"] = serde_json::json!(2);
        let mut bad_format = base.clone();
        bad_format["format"] = serde_json::json!("other");
        let mut blank_name = base.clone();
        blank_name["name"] = serde_json::json!("   ");
        let mut long_name = base.clone();
        long_name["name"] = serde_json::json!("a".repeat(49));
        let mut missing_light = base.clone();
        missing_light["palettes"]
            .as_object_mut()
            .unwrap()
            .remove("light");
        let mut with_css = base.clone();
        with_css["css"] = serde_json::json!("body { display: none }");
        let mut with_url = base.clone();
        with_url["palettes"]["dark"]["canvas"] =
            serde_json::json!("url(https://example.com/tracker)");
        let mut with_transparent = base.clone();
        with_transparent["palettes"]["dark"]["veil"] = serde_json::json!("transparent");
        let mut with_var = base.clone();
        with_var["palettes"]["dark"]["text"] = serde_json::json!("var(--secret)");
        let mut with_semicolon = base.clone();
        with_semicolon["palettes"]["dark"]["accent"] = serde_json::json!("#123456; color: red");

        for invalid in [
            serde_json::Value::Null,
            serde_json::json!([]),
            bad_version,
            bad_format,
            blank_name,
            long_name,
            missing_light,
            with_css,
            with_url,
            with_transparent,
            with_var,
            with_semicolon,
        ] {
            let err = parse_theme_file(&invalid.to_string()).unwrap_err();
            assert!(
                err.contains("Emc² version 1"),
                "unexpected error for {invalid}: {err}"
            );
        }

        assert!(parse_theme_file("invalid").unwrap_err().contains("valid JSON"));
        assert!(
            parse_theme_file(&" ".repeat(MAX_THEME_FILE_BYTES + 1))
                .unwrap_err()
                .contains("64 KB")
        );
        // Bound bytes, not characters ('é' is 2 bytes in UTF-8).
        assert!(
            parse_theme_file(&"é".repeat(MAX_THEME_FILE_BYTES / 2 + 1))
                .unwrap_err()
                .contains("64 KB")
        );
    }

    #[test]
    fn library_enforces_32_theme_cap_unique_ids_and_unique_names() {
        let theme = sample_theme();
        let mut bad_id = theme.clone();
        bad_id.id = "black".to_owned();
        assert!(bad_id.validated().is_err());

        assert!(validate_custom_themes(&[theme.clone(), theme.clone()]).is_err());

        let too_many: Vec<CustomTheme> = (0..33)
            .map(|i| CustomTheme {
                id: new_custom_theme_id(),
                name: format!("Theme {i}"),
                palettes: theme.palettes.clone(),
            })
            .collect();
        assert!(validate_custom_themes(&too_many).is_err());

        assert_eq!(unique_theme_name("nightfall", &[theme.clone()]), "nightfall (2)");
        let mut copy2 = theme.clone();
        copy2.name = "Nightfall (2)".to_owned();
        assert_eq!(
            unique_theme_name("Nightfall", &[theme.clone(), copy2]),
            "Nightfall (3)"
        );
        let mut long_existing = theme.clone();
        long_existing.name = "x".repeat(48);
        let deduped = unique_theme_name(&"x".repeat(48), &[long_existing]);
        assert!(deduped.chars().count() <= 48);
        assert!(deduped.ends_with(" (2)"));
    }

    #[test]
    fn library_save_edit_delete_and_round_trip() {
        let mut lib = CustomThemeLibrary::default();
        for i in 0..MAX_CUSTOM_THEMES {
            let saved = lib
                .save_theme(CustomTheme {
                    id: new_custom_theme_id(),
                    name: format!("Custom {i}"),
                    palettes: sample_theme().palettes,
                })
                .unwrap();
            assert_eq!(lib.active_id.as_deref(), Some(saved.id.as_str()));
        }
        assert!(lib.is_full());
        // 33rd theme is rejected.
        let overflow = lib.save_theme(CustomTheme {
            id: new_custom_theme_id(),
            name: "Overflow".to_owned(),
            palettes: sample_theme().palettes,
        });
        assert!(overflow.is_err());

        // Editing an existing theme succeeds even when full.
        let mut first = lib.themes[0].clone();
        first.name = "Renamed first".to_owned();
        lib.save_theme(first.clone()).unwrap();
        assert_eq!(lib.themes[0].name, "Renamed first");

        // Duplicate name (case-insensitive) is rejected.
        let mut dup = lib.themes[1].clone();
        dup.name = "renamed first".to_owned();
        assert!(lib.save_theme(dup).is_err());

        // Round-trip JSON persistence.
        let serialized = lib.serialize_json();
        let reloaded = CustomThemeLibrary::parse_json(&serialized);
        assert_eq!(reloaded, lib);

        // Deleting active theme clears active_id.
        assert!(lib.delete_theme(&first.id));
        assert_eq!(lib.active_id, None);
        assert_eq!(lib.themes.len(), MAX_CUSTOM_THEMES - 1);
    }

    #[test]
    fn export_filename_sanitizes_name() {
        assert_eq!(export_filename("Nightfall! 2026"), "nightfall-2026.emc2-theme.json");
        assert_eq!(export_filename("   !!!   "), "theme.emc2-theme.json");
    }
}
