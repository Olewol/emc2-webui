use gpui::{Context, Div, SharedString, div, prelude::*, px, rgb};

use crate::{Inbox, theme};

use super::{ActionKind, compact_button, help_disclosure_toggle, setting_row, settings_card};

impl Inbox {
    fn sync_sender_logos(&mut self, cx: &mut Context<Self>) {
        let Some(csrf) = self.csrf() else { return };
        self.settings_pages.busy = true;
        self.settings_pages.error = None;
        self.settings_pages.status = None;
        cx.notify();
        let api = self.api.clone();
        let work = cx
            .background_executor()
            .spawn(async move { api.sync_logos(&csrf) });
        cx.spawn(async move |this, cx| {
            let result = work.await;
            this.update(cx, |inbox, cx| {
                inbox.settings_pages.busy = false;
                match result {
                    Ok(summary) => {
                        let domain_word = if summary.total == 1 {
                            "domain"
                        } else {
                            "domains"
                        };
                        inbox.settings_pages.status = Some(format!(
                            "Logos scanned: {} company {}, {} found, {} not in the library{}.",
                            summary.total,
                            domain_word,
                            summary.found,
                            summary.missing,
                            if summary.failed > 0 {
                                format!(", {} failed", summary.failed)
                            } else {
                                String::new()
                            }
                        ));
                        inbox.settings_pages.logo_sync = Some(summary);
                        inbox.logo_requested.clear();
                    }
                    Err(err) => inbox.settings_pages.error = Some(err.to_string()),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub(crate) fn branding_section(&self, cx: &mut Context<Self>) -> Div {
        let palette = theme::palette();
        let busy = self.settings_pages.busy;
        let about_open = self.settings_pages.logos_about_open;
        let detail = self.settings_pages.logo_sync.as_ref().map(|summary| {
            let domain_word = if summary.total == 1 {
                "domain"
            } else {
                "domains"
            };
            SharedString::from(format!(
                "Last scan checked {} company {} ({} found, {} not in the library).",
                summary.total, domain_word, summary.found, summary.missing
            ))
        });

        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div().flex().child(
                            help_disclosure_toggle(
                                "logos-about-toggle",
                                "About company logos",
                                about_open,
                            )
                            .on_click(cx.listener(|inbox, _, _, cx| {
                                inbox.settings_pages.logos_about_open =
                                    !inbox.settings_pages.logos_about_open;
                                cx.notify();
                            })),
                        ),
                    )
                    .when(about_open, |section| {
                        section.child(
                            div()
                                .w_full()
                                .p_3()
                                .rounded(px(theme::CONTROL_RADIUS))
                                .border_1()
                                .border_color(rgb(palette.rule))
                                .bg(rgb(palette.soft))
                                .text_size(px(theme::PREVIEW_SIZE))
                                .text_color(rgb(palette.muted))
                                .child("Fetch missing company logos for cached senders from theSVG, an open brand icon library. Logos stay cached on this computer; unknown companies keep their letter."),
                        )
                    }),
            )
            .child(settings_card(vec![setting_row(
                "Company logos",
                detail,
                compact_button(
                    "settings-sync-logos",
                    if busy {
                        "Fetching…"
                    } else {
                        "Fetch company logos"
                    },
                    ActionKind::Secondary,
                    !busy,
                )
                .on_click(cx.listener(|inbox, _, _, cx| {
                    if !inbox.settings_pages.busy {
                        inbox.sync_sender_logos(cx);
                    }
                })),
            )]))
    }
}
