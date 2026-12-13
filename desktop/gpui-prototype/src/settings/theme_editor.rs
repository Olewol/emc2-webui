//! Custom theme editor, import, export, duplicate, and delete UI for Appearance settings.

use std::fs;

use emc2_gpui_prototype::{
    custom_themes::{
        CustomTheme, MAX_THEME_FILE_BYTES, PaletteField, ThemeScheme, export_filename,
        generate_palette, new_custom_theme_id, normalize_hex_color, parse_hex_u32,
        parse_theme_file, serialize_theme_file, unique_theme_name, validate_theme_name,
    },
    sidebar_layout::ThemePreset,
};
use gpui::{Context, Div, FontWeight, SharedString, div, prelude::*, px, rgb};

use crate::{
    Inbox, download_dir, theme,
    ui::{ActionKind, compact_button, segment_tab, segmented_group, setting_row, switch},
};

use super::{SettingsField, settings_card};

#[derive(Clone, Debug)]
pub(crate) struct ThemeEditorState {
    pub theme: CustomTheme,
    pub scheme: ThemeScheme,
    pub editing: bool,
    pub advanced: bool,
    pub color_inputs: [String; 12],
}

impl ThemeEditorState {
    fn new(theme: CustomTheme, scheme: ThemeScheme, editing: bool) -> Self {
        let color_inputs = inputs_for_palette(theme.palettes.for_scheme(scheme));
        Self {
            theme,
            scheme,
            editing,
            advanced: editing,
            color_inputs,
        }
    }

    pub(crate) fn color_input_mut(&mut self, field: PaletteField) -> &mut String {
        &mut self.color_inputs[field_index(field)]
    }

    fn sync_inputs_from_palette(&mut self) {
        self.color_inputs = inputs_for_palette(self.theme.palettes.for_scheme(self.scheme));
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ThemeImportState {
    pub json: String,
    pub reading: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum ThemeDialog {
    Editor(ThemeEditorState),
    Import(ThemeImportState),
    Delete(CustomTheme),
}

fn field_index(field: PaletteField) -> usize {
    PaletteField::ALL
        .iter()
        .position(|candidate| *candidate == field)
        .unwrap_or(0)
}

fn inputs_for_palette(palette: &emc2_gpui_prototype::custom_themes::CustomPalette) -> [String; 12] {
    std::array::from_fn(|index| palette.get(PaletteField::ALL[index]).to_owned())
}

impl Inbox {
    pub(crate) fn open_create_theme(
        &mut self,
        source: Option<CustomTheme>,
        cx: &mut Context<Self>,
    ) {
        if self.custom_themes.is_full() {
            self.settings_pages.error = Some(
                "You can save up to 32 custom themes. Delete one before adding another.".to_owned(),
            );
            cx.notify();
            return;
        }
        let prefs = self.sidebar.appearance;
        let dark_base = theme::palette_for(true, prefs.theme, prefs.accent);
        let light_base = theme::palette_for(false, prefs.theme, prefs.accent);
        let draft = self.custom_themes.create_draft(
            source.as_ref(),
            dark_base.frame,
            dark_base.accent,
            light_base.frame,
            light_base.accent,
        );
        let scheme = ThemeScheme::from_dark(theme::is_dark());
        let state = ThemeEditorState::new(draft, scheme, false);
        theme::set_preview_palette(Some((scheme, state.theme.palettes.for_scheme(scheme))));
        self.settings_pages.clear_feedback();
        self.settings_pages.theme_dialog = Some(ThemeDialog::Editor(state));
        cx.refresh_windows();
    }

    pub(crate) fn open_edit_theme(&mut self, existing: CustomTheme, cx: &mut Context<Self>) {
        let scheme = ThemeScheme::from_dark(theme::is_dark());
        let state = ThemeEditorState::new(existing, scheme, true);
        theme::set_preview_palette(Some((scheme, state.theme.palettes.for_scheme(scheme))));
        self.settings_pages.clear_feedback();
        self.settings_pages.theme_dialog = Some(ThemeDialog::Editor(state));
        cx.refresh_windows();
    }

    pub(crate) fn open_import_theme(&mut self, cx: &mut Context<Self>) {
        if self.custom_themes.is_full() {
            self.settings_pages.error = Some(
                "You can save up to 32 custom themes. Delete one before adding another.".to_owned(),
            );
            cx.notify();
            return;
        }
        theme::clear_preview();
        self.settings_pages.clear_feedback();
        self.settings_pages.theme_dialog = Some(ThemeDialog::Import(ThemeImportState::default()));
        cx.refresh_windows();
    }

    pub(crate) fn open_delete_theme(&mut self, existing: CustomTheme, cx: &mut Context<Self>) {
        theme::clear_preview();
        self.settings_pages.clear_feedback();
        self.settings_pages.theme_dialog = Some(ThemeDialog::Delete(existing));
        cx.refresh_windows();
    }

    pub(crate) fn close_theme_dialog(&mut self, cx: &mut Context<Self>) {
        let had_dialog = self.settings_pages.theme_dialog.take().is_some();
        if matches!(
            self.settings_pages.active_field,
            Some(
                SettingsField::CustomThemeName
                    | SettingsField::CustomThemeColor(_)
                    | SettingsField::ImportThemeJson
            )
        ) {
            self.settings_pages.active_field = None;
        }
        theme::clear_preview();
        if had_dialog {
            cx.refresh_windows();
        }
    }

    fn set_theme_editor_scheme(&mut self, scheme: ThemeScheme, cx: &mut Context<Self>) {
        if let Some(ThemeDialog::Editor(editor)) = &mut self.settings_pages.theme_dialog {
            editor.scheme = scheme;
            editor.sync_inputs_from_palette();
            theme::set_preview_palette(Some((scheme, editor.theme.palettes.for_scheme(scheme))));
            cx.refresh_windows();
        }
    }

    fn toggle_theme_editor_advanced(&mut self, cx: &mut Context<Self>) {
        if let Some(ThemeDialog::Editor(editor)) = &mut self.settings_pages.theme_dialog {
            editor.advanced = !editor.advanced;
            cx.notify();
        }
    }

    pub(crate) fn on_custom_theme_color_changed(
        &mut self,
        field: PaletteField,
        cx: &mut Context<Self>,
    ) {
        let Some(ThemeDialog::Editor(editor)) = &mut self.settings_pages.theme_dialog else {
            return;
        };
        let raw = editor.color_inputs[field_index(field)].clone();
        let Some(normalized) = normalize_hex_color(&raw) else {
            return;
        };
        let scheme = editor.scheme;
        let palette = editor.theme.palettes.for_scheme_mut(scheme);
        if palette.get(field) == normalized {
            return;
        }
        palette.set(field, normalized);
        if !editor.advanced && matches!(field, PaletteField::Canvas | PaletteField::Accent) {
            if let Some(generated) = generate_palette(&palette.canvas, &palette.accent, scheme) {
                *palette = generated;
                for candidate in PaletteField::ALL {
                    if candidate != field {
                        editor.color_inputs[field_index(candidate)] =
                            palette.get(candidate).to_owned();
                    }
                }
            }
        }
        theme::set_preview_palette(Some((scheme, editor.theme.palettes.for_scheme(scheme))));
        cx.refresh_windows();
    }

    fn save_custom_theme_draft(&mut self, cx: &mut Context<Self>) {
        let Some(ThemeDialog::Editor(editor)) = self.settings_pages.theme_dialog.clone() else {
            return;
        };
        let visible_fields: &[PaletteField] = if editor.advanced {
            &PaletteField::ALL
        } else {
            &PaletteField::BASIC
        };
        for &field in visible_fields {
            if normalize_hex_color(&editor.color_inputs[field_index(field)]).is_none() {
                self.settings_pages.error = Some(format!(
                    "Enter a valid hex color (#RGB or #RRGGBB) for {}.",
                    field.label()
                ));
                cx.notify();
                return;
            }
        }
        let name = match validate_theme_name(&editor.theme.name) {
            Ok(name) => name,
            Err(err) => {
                self.settings_pages.error = Some(err);
                cx.notify();
                return;
            }
        };
        let mut candidate = editor.theme;
        candidate.name = name;
        match self.custom_themes.save_theme(candidate) {
            Ok(saved) => {
                theme::set_custom_theme(Some(&saved));
                theme::clear_preview();
                if !self.save_custom_themes() {
                    self.settings_pages.error = Some(
                        "This theme could not be saved on this device. Your changes are still available here."
                            .to_owned(),
                    );
                    cx.refresh_windows();
                    return;
                }
                self.settings_pages.theme_dialog = None;
                self.settings_pages.active_field = None;
                self.settings_pages.error = None;
                self.settings_pages.status = Some(if editor.editing {
                    "Theme updated.".to_owned()
                } else {
                    "Theme saved.".to_owned()
                });
                cx.refresh_windows();
            }
            Err(err) => {
                self.settings_pages.error = Some(err);
                cx.notify();
            }
        }
    }

    fn pick_theme_import_file(&mut self, cx: &mut Context<Self>) {
        let Some(ThemeDialog::Import(state)) = &mut self.settings_pages.theme_dialog else {
            return;
        };
        if state.reading {
            return;
        }
        state.reading = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Import theme (.emc2-theme.json)".into()),
        });
        let executor = cx.background_executor().clone();
        cx.spawn(async move |this, cx| {
            let result = match picker.await {
                Ok(Ok(Some(paths))) => match paths.into_iter().next() {
                    Some(path) => {
                        executor
                            .spawn(async move {
                                let metadata = fs::metadata(&path).map_err(|_| {
                                    "This file could not be read. Try pasting its JSON.".to_owned()
                                })?;
                                if metadata.len() > MAX_THEME_FILE_BYTES as u64 {
                                    return Err(
                                        "Theme files must be 64 KB or smaller.".to_owned(),
                                    );
                                }
                                let bytes = fs::read(&path).map_err(|_| {
                                    "This file could not be read. Try pasting its JSON.".to_owned()
                                })?;
                                if bytes.len() > MAX_THEME_FILE_BYTES {
                                    return Err(
                                        "Theme files must be 64 KB or smaller.".to_owned(),
                                    );
                                }
                                String::from_utf8(bytes)
                                    .map(Some)
                                    .map_err(|_| "Choose a valid JSON theme file.".to_owned())
                            })
                            .await
                    }
                    None => Ok(None),
                },
                Ok(Ok(None)) => Ok(None),
                _ => Err("The file picker could not open.".to_owned()),
            };
            this.update(cx, |inbox, cx| {
                if let Some(ThemeDialog::Import(state)) = &mut inbox.settings_pages.theme_dialog {
                    state.reading = false;
                    match result {
                        Ok(Some(contents)) => {
                            state.json = contents;
                            inbox.settings_pages.error = None;
                        }
                        Ok(None) => {}
                        Err(err) => inbox.settings_pages.error = Some(err),
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn submit_import_theme(&mut self, cx: &mut Context<Self>) {
        let Some(ThemeDialog::Import(state)) = self.settings_pages.theme_dialog.clone() else {
            return;
        };
        if state.reading {
            return;
        }
        let imported = match parse_theme_file(&state.json) {
            Ok(theme) => theme,
            Err(err) => {
                self.settings_pages.error = Some(err);
                cx.notify();
                return;
            }
        };
        let theme = CustomTheme {
            id: new_custom_theme_id(),
            name: unique_theme_name(&imported.name, &self.custom_themes.themes),
            palettes: imported.palettes,
        };
        match self.custom_themes.save_theme(theme) {
            Ok(saved) => {
                theme::set_custom_theme(Some(&saved));
                if !self.save_custom_themes() {
                    self.settings_pages.error = Some(
                        "This theme could not be saved on this device. Your changes are still available here."
                            .to_owned(),
                    );
                    cx.refresh_windows();
                    return;
                }
                self.settings_pages.theme_dialog = None;
                self.settings_pages.active_field = None;
                self.settings_pages.error = None;
                self.settings_pages.status = Some(format!("Imported \"{}\".", saved.name));
                cx.refresh_windows();
            }
            Err(err) => {
                self.settings_pages.error = Some(err);
                cx.notify();
            }
        }
    }

    pub(crate) fn export_custom_theme(&mut self, custom: CustomTheme, cx: &mut Context<Self>) {
        let filename = export_filename(&custom.name);
        let contents = serialize_theme_file(&custom);
        let prompt = cx.prompt_for_new_path(&download_dir(), Some(&filename));
        let executor = cx.background_executor().clone();
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.spawn(async move |this, cx| {
            let result = match prompt.await {
                Ok(Ok(Some(path))) => {
                    executor
                        .spawn(async move {
                            emc2_gpui_prototype::custom_themes::write_file_atomically(
                                &path, &contents,
                            )
                            .map(|()| true)
                            .map_err(|_| "This theme could not be exported. Try again.".to_owned())
                        })
                        .await
                }
                Ok(Ok(None)) => Ok(false),
                _ => Err("This theme could not be exported. Try again.".to_owned()),
            };
            this.update(cx, |inbox, cx| {
                match result {
                    Ok(true) => inbox.settings_pages.status = Some("Theme exported.".to_owned()),
                    Ok(false) => {}
                    Err(err) => inbox.settings_pages.error = Some(err),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn confirm_delete_custom_theme(&mut self, cx: &mut Context<Self>) {
        let Some(ThemeDialog::Delete(target)) = self.settings_pages.theme_dialog.clone() else {
            return;
        };
        let was_active = self.custom_themes.active_id.as_deref() == Some(target.id.as_str());
        self.custom_themes.delete_theme(&target.id);
        if was_active {
            self.sidebar.appearance.theme = ThemePreset::Graphite;
            theme::set_preset(ThemePreset::Graphite);
            theme::set_custom_theme(None);
            self.save_sidebar();
        }
        if !self.save_custom_themes() {
            self.settings_pages.error = Some(
                "This theme could not be deleted on this device. Try again.".to_owned(),
            );
            cx.refresh_windows();
            return;
        }
        self.settings_pages.theme_dialog = None;
        self.settings_pages.error = None;
        self.settings_pages.status = Some(format!("Deleted \"{}\".", target.name));
        cx.refresh_windows();
    }

    pub(crate) fn theme_dialog_card(&self, cx: &mut Context<Self>) -> Option<Div> {
        let dialog = self.settings_pages.theme_dialog.as_ref()?;
        Some(match dialog {
            ThemeDialog::Editor(editor) => self.render_theme_editor_card(editor, cx),
            ThemeDialog::Import(import) => self.render_import_theme_card(import, cx),
            ThemeDialog::Delete(target) => self.render_delete_theme_card(target, cx),
        })
    }

    fn render_theme_editor_card(&self, editor: &ThemeEditorState, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let title = if editor.editing {
            "Edit theme"
        } else {
            "Create theme"
        };

        let header = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Live preview active"),
                    ),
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
                            .child("Name"),
                    )
                    .child(self.settings_text_box(
                        "theme-editor-name",
                        SettingsField::CustomThemeName,
                        &editor.theme.name,
                        "My theme",
                        false,
                        false,
                        cx,
                    )),
            )
            .into_any_element();

        let scheme_row = setting_row(
            "Edit palette",
            Some("Switch between dark and light palettes to preview each.".into()),
            segmented_group(ThemeScheme::ALL.into_iter().map(|scheme| {
                segment_tab(
                    SharedString::from(format!("theme-editor-scheme-{}", scheme.id())),
                    scheme.label(),
                    None,
                    editor.scheme == scheme,
                )
                .on_click(cx.listener(move |inbox, _, _, cx| {
                    inbox.set_theme_editor_scheme(scheme, cx);
                }))
            })),
        );

        let visible_fields: &[PaletteField] = if editor.advanced {
            &PaletteField::ALL
        } else {
            &PaletteField::BASIC
        };

        let colors_block = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_2()
            .children(visible_fields.iter().copied().map(|field| {
                let raw = &editor.color_inputs[field_index(field)];
                let swatch_color = parse_hex_u32(raw)
                    .unwrap_or_else(|| editor.theme.palettes.for_scheme(editor.scheme).color_u32(field));
                let valid = normalize_hex_color(raw).is_some();
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_size(px(theme::LABEL_SIZE))
                            .text_color(rgb(palette.ink))
                            .child(field.label()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .size(px(24.))
                                    .flex_none()
                                    .rounded(px(theme::CONTROL_RADIUS))
                                    .border_1()
                                    .border_color(rgb(if valid {
                                        palette.control_border
                                    } else {
                                        palette.danger
                                    }))
                                    .bg(rgb(swatch_color)),
                            )
                            .child(div().w(px(108.)).child(self.settings_text_box(
                                SharedString::from(format!("theme-color-{}", field.id())),
                                SettingsField::CustomThemeColor(field),
                                raw,
                                "#000000",
                                false,
                                false,
                                cx,
                            ))),
                    )
            }))
            .into_any_element();

        let advanced_row = setting_row(
            "Advanced colors",
            Some("Edit all 12 palette tokens individually.".into()),
            switch("theme-editor-advanced", editor.advanced).on_click(cx.listener(
                |inbox, _, _, cx| inbox.toggle_theme_editor_advanced(cx),
            )),
        );

        let actions = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .items_center()
            .justify_end()
            .gap_2()
            .child(
                compact_button("theme-editor-cancel", "Cancel", ActionKind::Secondary, true)
                    .on_click(cx.listener(|inbox, _, _, cx| inbox.close_theme_dialog(cx))),
            )
            .child(
                compact_button(
                    "theme-editor-save",
                    "Save theme",
                    ActionKind::Primary,
                    true,
                )
                .on_click(cx.listener(|inbox, _, _, cx| inbox.save_custom_theme_draft(cx))),
            )
            .into_any_element();

        settings_card(vec![header, scheme_row, colors_block, advanced_row, actions])
    }

    fn render_import_theme_card(&self, import: &ThemeImportState, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let can_submit = !import.reading && !import.json.trim().is_empty();
        let body = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_3()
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
                            .child("Import theme"),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Import a theme from a .emc2-theme.json file or pasted JSON."),
                    ),
            )
            .child(
                div().flex().items_center().gap_2().child(
                    compact_button(
                        "theme-import-pick-file",
                        if import.reading {
                            "Reading file…"
                        } else {
                            "Choose theme file"
                        },
                        ActionKind::Secondary,
                        !import.reading,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| inbox.pick_theme_import_file(cx))),
                ),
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
                            .child("Theme JSON"),
                    )
                    .child(self.settings_text_box(
                        "theme-import-json",
                        SettingsField::ImportThemeJson,
                        &import.json,
                        "Paste .emc2-theme.json contents here",
                        false,
                        true,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        compact_button(
                            "theme-import-cancel",
                            "Cancel",
                            ActionKind::Secondary,
                            true,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.close_theme_dialog(cx))),
                    )
                    .child(
                        compact_button(
                            "theme-import-submit",
                            if import.reading {
                                "Reading file…"
                            } else {
                                "Import theme"
                            },
                            ActionKind::Primary,
                            can_submit,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.submit_import_theme(cx))),
                    ),
            )
            .into_any_element();

        settings_card(vec![body])
    }

    fn render_delete_theme_card(&self, target: &CustomTheme, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let body = div()
            .w_full()
            .px_4()
            .py_3()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_size(px(theme::LABEL_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgb(palette.ink))
                            .child(format!("Delete \"{}\"", target.name)),
                    )
                    .child(
                        div()
                            .text_size(px(theme::PREVIEW_SIZE))
                            .text_color(rgb(palette.muted))
                            .child(
                                "Delete this custom theme from this device? The app will use the Graphite theme.",
                            ),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .child(
                        compact_button(
                            "theme-delete-cancel",
                            "Cancel",
                            ActionKind::Secondary,
                            true,
                        )
                        .on_click(cx.listener(|inbox, _, _, cx| inbox.close_theme_dialog(cx))),
                    )
                    .child(
                        compact_button(
                            "theme-delete-confirm",
                            "Delete theme",
                            ActionKind::Primary,
                            true,
                        )
                        .on_click(
                            cx.listener(|inbox, _, _, cx| inbox.confirm_delete_custom_theme(cx)),
                        ),
                    ),
            )
            .into_any_element();

        settings_card(vec![body])
    }
}
