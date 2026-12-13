use std::io::Write;
use std::path::{Path, PathBuf};

use emc2_gpui_prototype::{
    mail::{BACKUP_MAX_BYTES, BackupInboxSkipped, BackupPreview},
    updates::{self, UpdateStatus},
};
use gpui::{AnyElement, Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme, ui::action_button as account_action};

use super::{
    ActionKind, SettingsField, compact_button, section_heading, setting_row, settings_card, switch,
};

pub(crate) const BACKUP_PASSPHRASE_MIN: usize = 12;
pub(crate) const BACKUP_PASSPHRASE_MAX: usize = 1024;

pub(crate) const BACKUP_COUNT_LABELS: [(&str, &str); 9] = [
    ("commitment", "Commitments"),
    ("project", "Projects"),
    ("decision", "Decisions"),
    ("rule", "Sorting & Teach rules"),
    ("draft", "Drafts"),
    ("proposal", "AI review items"),
    ("template", "Templates"),
    ("signature", "Signatures"),
    ("workspaceMailState", "Inbox state (tabs, handled, snooze)"),
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BackupPreviewRow {
    pub key: &'static str,
    pub label: &'static str,
    pub in_file: usize,
    pub added: usize,
    pub skipped: usize,
}

pub(crate) fn backup_preview_rows(preview: &BackupPreview) -> Vec<BackupPreviewRow> {
    BACKUP_COUNT_LABELS
        .iter()
        .filter_map(|(key, label)| {
            let in_file = preview.manifest.counts.get(*key).copied().unwrap_or(0);
            let added = preview.added.get(*key).copied().unwrap_or(0);
            let skipped = preview.skipped.get(*key).copied().unwrap_or(0);
            if in_file == 0 && added == 0 && skipped == 0 {
                return None;
            }
            Some(BackupPreviewRow {
                key,
                label,
                in_file,
                added,
                skipped,
            })
        })
        .collect()
}

pub(crate) fn backup_inbox_skip_notes(skipped: &BackupInboxSkipped) -> Vec<String> {
    let mut notes = Vec::new();
    if skipped.account > 0 {
        notes.push(format!("{} account not connected", skipped.account));
    }
    if skipped.message > 0 {
        notes.push(format!("{} email not synced yet", skipped.message));
    }
    if skipped.local > 0 {
        notes.push(format!("{} already changed locally", skipped.local));
    }
    if skipped.limit > 0 {
        notes.push(format!("{} over limit", skipped.limit));
    }
    if skipped.filter > 0 {
        notes.push(format!("{} filtered", skipped.filter));
    }
    notes
}

pub(crate) fn validate_import_passphrase(passphrase: &str) -> Result<(), &'static str> {
    let len = passphrase.encode_utf16().count();
    if len < BACKUP_PASSPHRASE_MIN {
        return Err("Passphrase must be at least 12 characters.");
    }
    if len > BACKUP_PASSPHRASE_MAX {
        return Err("Passphrase must be 1024 characters or fewer.");
    }
    Ok(())
}

pub(crate) fn validate_export_passphrase(
    passphrase: &str,
    confirm: &str,
) -> Result<(), &'static str> {
    validate_import_passphrase(passphrase)?;
    if passphrase != confirm {
        return Err("Passphrases do not match.");
    }
    Ok(())
}

pub(crate) fn default_backup_filename() -> String {
    "emc2-workspace-backup.emc2backup".to_owned()
}

fn write_backup_atomically(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("backup.emc2backup");
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let staged = parent.join(format!(
        ".{file_name}.tmp.{}.{nonce}",
        std::process::id()
    ));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let write_result = (|| -> std::io::Result<()> {
        let mut file = options.open(&staged)?;
        file.write_all(data)?;
        file.sync_all()?;
        std::fs::rename(&staged, path)?;
        Ok(())
    })();
    if write_result.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    write_result
}

fn backup_dir() -> PathBuf {
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) {
        let downloads = PathBuf::from(&home).join("Downloads");
        if downloads.is_dir() {
            return downloads;
        }
        return PathBuf::from(home);
    }
    PathBuf::from(".")
}

fn fact_value(text: impl Into<SharedString>) -> Div {
    let palette = theme::palette();
    div()
        .text_size(px(theme::LABEL_SIZE))
        .text_color(rgb(palette.muted))
        .child(text.into())
}

impl Inbox {
    fn export_workspace_backup(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let passphrase = self.settings_pages.backup_passphrase.clone();
        let confirm = self.settings_pages.backup_confirm_passphrase.clone();
        if let Err(msg) = validate_export_passphrase(&passphrase, &confirm) {
            self.settings_pages.backup_error = Some(msg.to_owned());
            self.settings_pages.backup_status = None;
            cx.notify();
            return;
        }
        self.settings_pages.backup_error = None;
        self.settings_pages.backup_status = None;
        let prompt = cx.prompt_for_new_path(&backup_dir(), Some(&default_backup_filename()));
        let api = self.api.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let path = match prompt.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    this.update(cx, |inbox, cx| {
                        inbox.settings_pages.backup_error = Some(err.to_string());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.backup_busy = true;
                cx.notify();
            })
            .ok();
            let result = executor
                .spawn(async move {
                    let exported = api.export_workspace_backup(&csrf, &passphrase)?;
                    write_backup_atomically(&path, exported.file.as_bytes())?;
                    Ok::<usize, Box<dyn std::error::Error + Send + Sync>>(exported.file.len())
                })
                .await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.backup_busy = false;
                match result {
                    Ok(size) => {
                        inbox.settings_pages.backup_passphrase.clear();
                        inbox.settings_pages.backup_confirm_passphrase.clear();
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.backup_status = Some(format!(
                            "Encrypted backup saved ({} KB).",
                            (size / 1024).max(1)
                        ));
                    }
                    Err(err) => {
                        inbox.settings_pages.backup_error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn preview_workspace_backup(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let passphrase = self.settings_pages.backup_passphrase.clone();
        if let Err(msg) = validate_import_passphrase(&passphrase) {
            self.settings_pages.backup_error = Some(msg.to_owned());
            self.settings_pages.backup_status = None;
            cx.notify();
            return;
        }
        self.settings_pages.backup_error = None;
        self.settings_pages.backup_status = None;
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Choose an encrypted workspace backup".into()),
        });
        let api = self.api.clone();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let path = match picker.await {
                Ok(Ok(Some(mut paths))) => match paths.pop() {
                    Some(path) => path,
                    None => return,
                },
                Ok(Ok(None)) | Err(_) => return,
                Ok(Err(err)) => {
                    this.update(cx, |inbox, cx| {
                        inbox.settings_pages.backup_error = Some(err.to_string());
                        cx.notify();
                    })
                    .ok();
                    return;
                }
            };
            let file_name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("backup.emc2backup")
                .to_owned();
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.backup_busy = true;
                cx.notify();
            })
            .ok();
            let result = executor
                .spawn(async move {
                    let meta = std::fs::metadata(&path)?;
                    if meta.len() as usize > BACKUP_MAX_BYTES {
                        return Err::<_, Box<dyn std::error::Error + Send + Sync>>(
                            "Backup file exceeds the 128 MB limit.".into(),
                        );
                    }
                    let file = std::fs::read_to_string(&path)?;
                    let preview = api.preview_workspace_backup(&csrf, &file, &passphrase)?;
                    Ok((preview, file))
                })
                .await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.backup_busy = false;
                match result {
                    Ok((preview, file)) => {
                        inbox.settings_pages.backup_preview = Some(preview);
                        inbox.settings_pages.backup_file_name = Some(file_name);
                        inbox.settings_pages.backup_file = Some(file);
                        inbox.settings_pages.backup_status =
                            Some("Backup decrypted. Review changes before merging.".to_owned());
                    }
                    Err(err) => {
                        inbox.settings_pages.backup_preview = None;
                        inbox.settings_pages.backup_file_name = None;
                        inbox.settings_pages.backup_file = None;
                        inbox.settings_pages.backup_error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn import_workspace_backup(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        let Some(preview) = self.settings_pages.backup_preview.clone() else {
            return;
        };
        let Some(file) = self.settings_pages.backup_file.clone() else {
            return;
        };
        let passphrase = self.settings_pages.backup_passphrase.clone();
        if let Err(msg) = validate_import_passphrase(&passphrase) {
            self.settings_pages.backup_error = Some(msg.to_owned());
            cx.notify();
            return;
        }
        self.settings_pages.backup_busy = true;
        self.settings_pages.backup_error = None;
        self.settings_pages.backup_status = None;
        cx.notify();
        let api = self.api.clone();
        let token = preview.preview_token;
        let work = cx
            .background_executor()
            .spawn(async move { api.import_workspace_backup(&csrf, &file, &passphrase, &token) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.backup_busy = false;
                match result {
                    Ok(merged) => {
                        let total_added: usize = merged.added.values().sum();
                        inbox.settings_pages.backup_preview = None;
                        inbox.settings_pages.backup_file_name = None;
                        inbox.settings_pages.backup_file = None;
                        inbox.settings_pages.backup_passphrase.clear();
                        inbox.settings_pages.backup_confirm_passphrase.clear();
                        inbox.settings_pages.signature_drafts.clear();
                        inbox.settings_pages.editing_template = None;
                        inbox.settings_pages.grants = None;
                        inbox.settings_pages.saved_views = None;
                        inbox.settings_pages.active_field = None;
                        inbox.settings_pages.backup_status = Some(format!(
                            "Workspace backup merged ({total_added} item{} added).",
                            if total_added == 1 { "" } else { "s" }
                        ));
                    }
                    Err(err) => {
                        inbox.settings_pages.backup_error = Some(err.to_string());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn backup_card(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.backup_busy;
        let mut rows: Vec<AnyElement> = Vec::new();

        rows.push(
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .flex_col()
                .gap_2p5()
                .child(
                    div()
                        .text_size(px(theme::PREVIEW_SIZE))
                        .text_color(rgb(palette.muted))
                        .child("Save an encrypted copy of your Emc² workspace or merge a backup into this profile. Backups include settings, Inbox state, projects, commitments, saved items, sorting rules, sender logos, contacts, templates, signatures, drafts and assistant definitions. Credentials, OAuth tokens, agent secrets, MCP tokens and cached provider mail bodies are never exported."),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Passphrase"),
                        )
                        .child(self.settings_text_box(
                            "backup-passphrase-input",
                            SettingsField::BackupPassphrase,
                            &self.settings_pages.backup_passphrase,
                            "At least 12 characters",
                            true,
                            false,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Confirm passphrase (for export)"),
                        )
                        .child(self.settings_text_box(
                            "backup-confirm-input",
                            SettingsField::BackupConfirmPassphrase,
                            &self.settings_pages.backup_confirm_passphrase,
                            "Re-enter passphrase to export",
                            true,
                            false,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            compact_button(
                                "backup-export-btn",
                                "Export encrypted backup",
                                ActionKind::Primary,
                                !busy,
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                if !inbox.settings_pages.backup_busy {
                                    inbox.export_workspace_backup(cx);
                                }
                            })),
                        )
                        .child(
                            compact_button(
                                "backup-preview-btn",
                                "Preview backup file",
                                ActionKind::Secondary,
                                !busy,
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                if !inbox.settings_pages.backup_busy {
                                    inbox.preview_workspace_backup(cx);
                                }
                            })),
                        ),
                )
                .when_some(self.settings_pages.backup_error.clone(), |col, err| {
                    col.child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.danger))
                            .child(err),
                    )
                })
                .when_some(self.settings_pages.backup_status.clone(), |col, msg| {
                    col.child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.accent))
                            .child(msg),
                    )
                })
                .into_any_element(),
        );

        if let Some(preview) = &self.settings_pages.backup_preview {
            let preview_rows = backup_preview_rows(preview);
            let skip_notes = backup_inbox_skip_notes(&preview.inbox_skipped);
            let file_label = self
                .settings_pages
                .backup_file_name
                .as_deref()
                .unwrap_or("Workspace backup");
            let meta_line = format!(
                "Created {} · Emc² {}",
                if preview.manifest.created_at.is_empty() {
                    "unknown date"
                } else {
                    &preview.manifest.created_at
                },
                if preview.manifest.app_version.is_empty() {
                    "unknown"
                } else {
                    &preview.manifest.app_version
                }
            );

            rows.push(
                div()
                    .w_full()
                    .px_4()
                    .py_3()
                    .flex()
                    .flex_col()
                    .gap_2p5()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(
                                div()
                                    .text_size(px(theme::LABEL_SIZE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.ink))
                                    .child(format!("Import preview: {file_label}")),
                            )
                            .child(
                                div()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .text_color(rgb(palette.muted))
                                    .child(meta_line),
                            ),
                    )
                    .when(preview.missing_accounts > 0, |col| {
                        col.child(
                            div()
                                .px_3()
                                .py_2()
                                .rounded(px(theme::CONTROL_RADIUS))
                                .border_1()
                                .border_color(rgb(palette.rule))
                                .bg(rgb(palette.soft))
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.ink))
                                .child(format!(
                                    "{} account{} in this backup {} not connected here. Connect each backup account first, with a matching email address and provider, before merging.",
                                    preview.missing_accounts,
                                    if preview.missing_accounts == 1 { "" } else { "s" },
                                    if preview.missing_accounts == 1 { "is" } else { "are" },
                                )),
                        )
                    })
                    .child(
                        div()
                            .w_full()
                            .rounded(px(theme::CONTROL_RADIUS))
                            .border_1()
                            .border_color(rgb(palette.rule))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .px_3()
                                    .py_1p5()
                                    .bg(rgb(palette.soft))
                                    .border_b_1()
                                    .border_color(rgb(palette.rule))
                                    .flex()
                                    .items_center()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgb(palette.muted))
                                    .child(div().flex_1().child("Section"))
                                    .child(div().w(px(64.)).child("In file"))
                                    .child(div().w(px(64.)).child("Will add"))
                                    .child(div().w(px(64.)).child("Skipped")),
                            )
                            .children(preview_rows.into_iter().map(|row| {
                                div()
                                    .px_3()
                                    .py_1p5()
                                    .border_t_1()
                                    .border_color(rgb(palette.rule))
                                    .flex()
                                    .items_center()
                                    .text_size(px(theme::PREVIEW_SIZE))
                                    .child(
                                        div()
                                            .flex_1()
                                            .text_color(rgb(palette.ink))
                                            .child(row.label),
                                    )
                                    .child(
                                        div()
                                            .w(px(64.))
                                            .text_color(rgb(palette.muted))
                                            .child(row.in_file.to_string()),
                                    )
                                    .child(
                                        div()
                                            .w(px(64.))
                                            .text_color(rgb(palette.ink))
                                            .child(row.added.to_string()),
                                    )
                                    .child(
                                        div()
                                            .w(px(64.))
                                            .text_color(rgb(palette.muted))
                                            .child(row.skipped.to_string()),
                                    )
                            })),
                    )
                    .when(!skip_notes.is_empty(), |col| {
                        col.child(
                            div()
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child(format!("Inbox items skipped: {}", skip_notes.join(" · "))),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                compact_button(
                                    "backup-merge-btn",
                                    "Merge into this workspace",
                                    ActionKind::Primary,
                                    !busy && preview.missing_accounts == 0,
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    let missing = inbox
                                        .settings_pages
                                        .backup_preview
                                        .as_ref()
                                        .is_some_and(|p| p.missing_accounts > 0);
                                    if !inbox.settings_pages.backup_busy && !missing {
                                        inbox.import_workspace_backup(cx);
                                    }
                                })),
                            )
                            .child(
                                compact_button(
                                    "backup-cancel-btn",
                                    "Cancel",
                                    ActionKind::Secondary,
                                    !busy,
                                )
                                .on_click(cx.listener(|inbox, _, _, cx| {
                                    inbox.settings_pages.backup_preview = None;
                                    inbox.settings_pages.backup_file_name = None;
                                    inbox.settings_pages.backup_file = None;
                                    inbox.settings_pages.backup_error = None;
                                    inbox.settings_pages.backup_status = None;
                                    cx.notify();
                                })),
                            ),
                    )
                    .into_any_element(),
            );
        }

        settings_card(rows)
    }

    pub(crate) fn about_section(&self, cx: &mut Context<Self>) -> Div {
        let accounts = self.rail_accounts();
        let update_control = match &self.update_status {
            UpdateStatus::Available(update) => {
                let url = update.download_url.clone();
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        account_action(
                            "settings-download-update",
                            "Download",
                            &self.update_focus[0],
                            ActionKind::Primary,
                            true,
                        )
                        .on_click(move |_, _, cx| cx.open_url(&url)),
                    )
                    .child(
                        account_action(
                            "settings-check-updates",
                            "Check again",
                            &self.update_focus[1],
                            ActionKind::Secondary,
                            true,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.check_updates(cx))),
                    )
                    .into_any_element()
            }
            _ => account_action(
                "settings-check-updates",
                "Check for updates",
                &self.update_focus[1],
                ActionKind::Secondary,
                !self.update_status.is_checking(),
            )
            .on_click(cx.listener(|inbox, _, _, cx| inbox.check_updates(cx)))
            .into_any_element(),
        };

        let version_card = settings_card(vec![
            setting_row(
                "Version",
                None,
                fact_value(format!("Emc² {}", updates::app_version())),
            ),
            setting_row(
                "Updates",
                Some(self.update_status.description(self.update_channel).into()),
                update_control,
            ),
            setting_row(
                "Receive nightly updates",
                Some(
                    "Nightlies can be less reliable and use the same local data. Back up first. Switching back to stable does not downgrade the app."
                        .into(),
                ),
                switch("settings-nightly-channel", self.update_channel.is_nightly())
                    .on_click(cx.listener(|inbox, _, _, cx| inbox.toggle_update_channel(cx))),
            ),
        ]);

        let facts_card = settings_card(vec![
            setting_row(
                "Storage",
                Some("Mail, accounts and settings stay encrypted on this computer.".into()),
                fact_value(format!(
                    "{} account{}",
                    accounts.len(),
                    if accounts.len() == 1 { "" } else { "s" }
                )),
            ),
            setting_row(
                "Sync",
                Some("Mail refreshes in the background while Emc² is open.".into()),
                fact_value("Automatic"),
            ),
            setting_row(
                "Closing",
                Some(
                    "Closing the window keeps Emc² running in the system tray so new mail still arrives. Use Quit from the tray menu to exit."
                        .into(),
                ),
                fact_value("Tray"),
            ),
            setting_row(
                "Notifications",
                Some("Desktop notifications can be tuned per account in Notifications.".into()),
                fact_value("OS native"),
            ),
            setting_row(
                "Archive",
                Some("Marking mail Done archives it in your mailbox. Nothing is deleted.".into()),
                fact_value("Never deletes"),
            ),
            setting_row(
                "Snooze",
                Some("Snoozed mail returns to your Inbox locally on this computer.".into()),
                fact_value("Local"),
            ),
            setting_row(
                "Disconnect",
                Some(
                    "Disconnecting an account removes its local copy and saved credentials from this computer without touching your provider."
                        .into(),
                ),
                fact_value("Local only"),
            ),
        ]);

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(version_card)
            .child(section_heading("Encrypted workspace backup"))
            .child(self.backup_card(cx))
            .child(section_heading("Storage and behavior"))
            .child(facts_card)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use emc2_gpui_prototype::mail::BackupManifest;

    use super::*;

    #[test]
    fn backup_preview_rows_filters_empty_and_preserves_order() {
        let preview = BackupPreview {
            manifest: BackupManifest {
                format_version: 1,
                app_version: "0.4.0".to_owned(),
                created_at: "2026-12-13T00:00:00Z".to_owned(),
                counts: BTreeMap::from([
                    ("commitment".to_owned(), 2),
                    ("project".to_owned(), 3),
                    ("template".to_owned(), 0),
                ]),
            },
            added: BTreeMap::from([("project".to_owned(), 2)]),
            skipped: BTreeMap::from([("commitment".to_owned(), 2), ("project".to_owned(), 1)]),
            missing_accounts: 1,
            inbox_skipped: BackupInboxSkipped {
                account: 4,
                message: 2,
                local: 1,
                limit: 0,
                filter: 0,
            },
            preview_token: "tok-1".to_owned(),
        };

        let rows = backup_preview_rows(&preview);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].key, "commitment");
        assert_eq!(rows[0].in_file, 2);
        assert_eq!(rows[0].added, 0);
        assert_eq!(rows[0].skipped, 2);
        assert_eq!(rows[1].key, "project");
        assert_eq!(rows[1].in_file, 3);
        assert_eq!(rows[1].added, 2);
        assert_eq!(rows[1].skipped, 1);

        let notes = backup_inbox_skip_notes(&preview.inbox_skipped);
        assert_eq!(
            notes,
            vec![
                "4 account not connected",
                "2 email not synced yet",
                "1 already changed locally",
            ]
        );
    }

    #[test]
    fn backup_passphrase_validation_enforces_length_and_confirmation() {
        assert!(validate_import_passphrase("short").is_err());
        assert!(validate_import_passphrase("twelve-chars").is_ok());
        assert!(validate_import_passphrase("\u{1F511}\u{1F511}\u{1F511}\u{1F511}\u{1F511}\u{1F511}").is_ok());
        assert!(validate_import_passphrase(&"a".repeat(BACKUP_PASSPHRASE_MAX + 1)).is_err());

        assert!(validate_export_passphrase("twelve-chars", "different-12").is_err());
        assert!(validate_export_passphrase("twelve-chars", "twelve-chars").is_ok());
    }
}
