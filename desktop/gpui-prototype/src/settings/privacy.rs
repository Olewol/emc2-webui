use std::collections::HashSet;

use emc2_gpui_prototype::{
    mail::PrivacyWords,
    privacy::{
        PRIVACY_MASK, PRIVACY_WORDS_HIDDEN_MAX, PRIVACY_WORDS_VISIBLE_MAX, add_hidden_word,
        add_visible_word, learned_owner_names, remove_hidden_word, remove_visible_word,
        validate_privacy_word,
    },
};
use gpui::{AnyElement, Context, Div, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme};

use super::{
    ActionKind, SettingsField, compact_button, section_heading, setting_row, settings_card, switch,
};

impl Inbox {
    fn current_privacy_words(&self) -> PrivacyWords {
        self.snapshot
            .as_ref()
            .map(|snapshot| snapshot.privacy_words.clone())
            .unwrap_or_default()
    }

    pub(super) fn submit_privacy_hidden(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.busy {
            return;
        }
        let words = self.current_privacy_words();
        let raw = self.settings_pages.privacy_hidden_input.clone();
        match add_hidden_word(&words, &raw) {
            Ok(next) => self.save_privacy_words(
                next,
                Some(SettingsField::PrivacyHiddenInput),
                "Added to Always hide.",
                cx,
            ),
            Err(message) => {
                self.settings_pages.error = Some(message.to_owned());
                self.settings_pages.status = None;
                cx.notify();
            }
        }
    }

    pub(super) fn submit_privacy_visible(&mut self, cx: &mut Context<Self>) {
        if self.settings_pages.busy {
            return;
        }
        let words = self.current_privacy_words();
        let raw = self.settings_pages.privacy_visible_input.clone();
        match add_visible_word(&words, &raw) {
            Ok(next) => self.save_privacy_words(
                next,
                Some(SettingsField::PrivacyVisibleInput),
                "Added to Never hide.",
                cx,
            ),
            Err(message) => {
                self.settings_pages.error = Some(message.to_owned());
                self.settings_pages.status = None;
                cx.notify();
            }
        }
    }

    fn save_privacy_words(
        &mut self,
        next: PrivacyWords,
        clear_field: Option<SettingsField>,
        status_message: &'static str,
        cx: &mut Context<Self>,
    ) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.save_privacy_words(&csrf, &next) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(saved) => {
                        if let Some(snapshot) = &mut inbox.snapshot {
                            snapshot.privacy_words = saved;
                        }
                        match clear_field {
                            Some(SettingsField::PrivacyHiddenInput) => {
                                inbox.settings_pages.privacy_hidden_input.clear();
                                inbox.settings_pages.active_field = None;
                            }
                            Some(SettingsField::PrivacyVisibleInput) => {
                                inbox.settings_pages.privacy_visible_input.clear();
                                inbox.settings_pages.active_field = None;
                            }
                            _ => {}
                        }
                        inbox.settings_pages.status = Some(status_message.to_owned());
                        inbox.refresh(cx);
                        if inbox.settings.privacy
                            && let Some(row) = inbox.open
                        {
                            inbox.open_row(row, cx);
                        }
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn privacy_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let privacy_on = self.settings.privacy;
        let words = self.current_privacy_words();
        let visible_set: HashSet<String> = words
            .visible
            .iter()
            .map(|value| value.to_lowercase())
            .collect();
        let learned = self
            .snapshot
            .as_ref()
            .map(|snapshot| learned_owner_names(&snapshot.accounts, &snapshot.messages))
            .unwrap_or_default();

        let note = |text: String| {
            div()
                .text_size(px(theme::PREVIEW_SIZE))
                .text_color(rgb(palette.muted))
                .child(text)
        };

        let toggles_card = settings_card(vec![
            setting_row(
                "Hide personal information",
                Some("Hides names, addresses and mail text until you turn it off.".into()),
                switch("settings-privacy", privacy_on).on_click(
                    cx.listener(|inbox, _, _, cx| inbox.update_reader_settings(true, cx)),
                ),
            ),
            setting_row(
                "Load remote images",
                Some(
                    if privacy_on {
                        "Shown only for this privacy session."
                    } else {
                        "Saved on this computer."
                    }
                    .into(),
                ),
                switch("settings-images", self.settings.images()).on_click(
                    cx.listener(|inbox, _, _, cx| inbox.update_reader_settings(false, cx)),
                ),
            ),
        ]);

        let hidden_valid = validate_privacy_word(&self.settings_pages.privacy_hidden_input).is_ok();
        let hidden_full = words.hidden.len() >= PRIVACY_WORDS_HIDDEN_MAX;
        let mut hidden_rows: Vec<AnyElement> = vec![
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().child(self.settings_text_box(
                    "privacy-hidden-input",
                    SettingsField::PrivacyHiddenInput,
                    &self.settings_pages.privacy_hidden_input,
                    "Name or word to hide",
                    false,
                    false,
                    cx,
                )))
                .child(
                    compact_button(
                        "privacy-add-hidden",
                        "Hide",
                        ActionKind::Primary,
                        !busy && !hidden_full && hidden_valid,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.submit_privacy_hidden(cx);
                    })),
                )
                .into_any_element(),
        ];
        if words.hidden.is_empty() {
            hidden_rows.push(setting_row("No names added.", None, div()));
        } else {
            for (index, value) in words.hidden.iter().enumerate() {
                let target = value.clone();
                let display = if privacy_on {
                    PRIVACY_MASK.to_owned()
                } else {
                    value.clone()
                };
                hidden_rows.push(setting_row(
                    display,
                    None,
                    compact_button(
                        SharedString::from(format!("privacy-remove-hidden-{index}")),
                        "Remove",
                        ActionKind::Secondary,
                        !busy,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            let next = remove_hidden_word(&inbox.current_privacy_words(), &target);
                            inbox.save_privacy_words(next, None, "Removed from Always hide.", cx);
                        }
                    })),
                ));
            }
        }

        let visible_valid =
            validate_privacy_word(&self.settings_pages.privacy_visible_input).is_ok();
        let visible_full = words.visible.len() >= PRIVACY_WORDS_VISIBLE_MAX;
        let mut visible_rows: Vec<AnyElement> = vec![
            div()
                .w_full()
                .px_4()
                .py_3()
                .flex()
                .items_center()
                .gap_2()
                .child(div().flex_1().min_w_0().child(self.settings_text_box(
                    "privacy-visible-input",
                    SettingsField::PrivacyVisibleInput,
                    &self.settings_pages.privacy_visible_input,
                    "Business or word to keep visible",
                    false,
                    false,
                    cx,
                )))
                .child(
                    compact_button(
                        "privacy-add-visible",
                        "Keep visible",
                        ActionKind::Primary,
                        !busy && !visible_full && visible_valid,
                    )
                    .on_click(cx.listener(|inbox, _, _, cx| {
                        inbox.submit_privacy_visible(cx);
                    })),
                )
                .into_any_element(),
        ];
        if words.visible.is_empty() {
            visible_rows.push(setting_row("No names kept visible.", None, div()));
        } else {
            for (index, value) in words.visible.iter().enumerate() {
                let target = value.clone();
                visible_rows.push(setting_row(
                    value.clone(),
                    None,
                    compact_button(
                        SharedString::from(format!("privacy-remove-visible-{index}")),
                        "Remove",
                        ActionKind::Secondary,
                        !busy,
                    )
                    .on_click(cx.listener(move |inbox, _, _, cx| {
                        if !inbox.settings_pages.busy {
                            let next = remove_visible_word(&inbox.current_privacy_words(), &target);
                            inbox.save_privacy_words(next, None, "Removed from Never hide.", cx);
                        }
                    })),
                ));
            }
        }

        let learned_rows: Vec<AnyElement> = if learned.is_empty() {
            vec![setting_row("No names learned yet.", None, div())]
        } else {
            learned
                .iter()
                .enumerate()
                .map(|(index, value)| {
                    let display = if privacy_on {
                        PRIVACY_MASK.to_owned()
                    } else {
                        value.clone()
                    };
                    let kept = visible_set.contains(&value.to_lowercase());
                    let keepable = validate_privacy_word(value).is_ok();
                    let trailing: AnyElement = if kept {
                        div()
                            .flex_none()
                            .text_size(px(theme::LABEL_SIZE))
                            .text_color(rgb(palette.muted))
                            .child("Kept visible")
                            .into_any_element()
                    } else if !keepable {
                        div().into_any_element()
                    } else {
                        let keep_value = value.clone();
                        compact_button(
                            SharedString::from(format!("privacy-keep-visible-{index}")),
                            "Keep visible",
                            ActionKind::Secondary,
                            !busy && !visible_full,
                        )
                        .on_click(cx.listener(move |inbox, _, _, cx| {
                            if !inbox.settings_pages.busy {
                                match add_visible_word(&inbox.current_privacy_words(), &keep_value)
                                {
                                    Ok(next) => inbox.save_privacy_words(
                                        next,
                                        None,
                                        "Added to Never hide.",
                                        cx,
                                    ),
                                    Err(message) => {
                                        inbox.settings_pages.error = Some(message.to_owned());
                                        cx.notify();
                                    }
                                }
                            }
                        }))
                        .into_any_element()
                    };
                    setting_row(display, None, trailing)
                })
                .collect()
        };

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(toggles_card)
            .child(note(
                "When personal information is hidden, Emc² hides email addresses, US postal addresses, your names and the names of people you write with. Business senders whose name matches their own domain stay visible. Use these lists to correct either side.".to_owned(),
            ))
            .child(section_heading("Always hide"))
            .child(settings_card(hidden_rows))
            .when(hidden_full, |section| {
                section.child(note(format!(
                    "The hidden list is full ({PRIVACY_WORDS_HIDDEN_MAX} names)."
                )))
            })
            .child(section_heading("Never hide"))
            .child(settings_card(visible_rows))
            .when(visible_full, |section| {
                section.child(note(format!(
                    "The visible list is full ({PRIVACY_WORDS_VISIBLE_MAX} names)."
                )))
            })
            .child(section_heading("Learned from your mail"))
            .child(note(
                "Your names from To and Cc headers and from mail you sent. They are hidden automatically.".to_owned(),
            ))
            .child(settings_card(learned_rows))
    }
}
