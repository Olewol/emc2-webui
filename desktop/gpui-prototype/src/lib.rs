pub mod account;
pub mod compose;
pub mod compose_format;
pub mod compose_text;
pub mod custom_themes;
pub mod interaction;
pub mod mail;
pub mod mail_date;
pub mod notification_policy;
pub mod preview;
pub mod privacy;
#[cfg(windows)]
pub mod profile_access;
#[cfg(any(windows, test))]
mod profile_key;
pub mod reader_model;
pub mod sender;
pub mod settings_sections;
pub mod sidebar_layout;
#[cfg(any(windows, test))]
pub mod tray_lifecycle;
pub mod updates;
#[cfg(windows)]
pub mod windows_app_id;
#[cfg(windows)]
pub mod windows_frame;
#[cfg(any(windows, test))]
pub mod windows_ime;
pub mod workspace;
