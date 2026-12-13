use super::*;

pub(super) struct Commands {
    input: gpui::Entity<compose_input::ComposeInput>,
    return_focus: Option<FocusHandle>,
    open: bool,
    active: usize,
    button: FocusHandle,
    scroll: gpui::ScrollHandle,
}

#[derive(Clone, Copy)]
enum Run {
    Open,
    Mail(MailAction),
    Reply(bool),
    New,
    Drafts,
    Search,
    Sync,
    Undo,
}

struct Command {
    label: &'static str,
    key: String,
    run: Run,
    disabled: Option<&'static str>,
}

impl Commands {
    pub fn new(
        owner: gpui::WeakEntity<Inbox>,
        window: &mut Window,
        cx: &mut Context<Inbox>,
    ) -> (Self, [gpui::Subscription; 2]) {
        let focus = cx.focus_handle().tab_stop(true);
        let input = cx.new(|_| {
            compose_input::ComposeInput::new(
                owner,
                focus.clone(),
                compose_input::ComposeInput::COMMANDS,
            )
        });
        let observe = cx.observe(&input, |inbox, _, cx| {
            inbox.commands.active = 0;
            cx.notify();
        });
        let blur = cx.on_blur(&focus, window, |inbox, window, cx| {
            inbox
                .commands
                .input
                .update(cx, |input, cx| input.blur(window, cx));
        });
        (
            Self {
                input,
                return_focus: None,
                open: false,
                active: 0,
                button: cx.focus_handle().tab_stop(true),
                scroll: gpui::ScrollHandle::new(),
            },
            [observe, blur],
        )
    }

    pub fn visible(&self) -> bool {
        self.open
    }
}

fn matches(command: &Command, query: &str) -> bool {
    let text = format!("{} {}", command.label, command.key).to_lowercase();
    query.split_whitespace().all(|word| text.contains(word))
}

fn palette_navigation_key(key: &str, composing: bool) -> bool {
    key == "escape" || !composing && matches!(key, "up" | "down" | "tab" | "enter")
}

impl Inbox {
    pub fn commands_button(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        toolbar_icon(
            "open-commands",
            "commands",
            if cfg!(target_os = "macos") {
                "Commands (⌘K)"
            } else {
                "Commands (Ctrl+K)"
            },
            &self.commands.button,
            true,
        )
        .on_click(cx.listener(|inbox, _, window, cx| inbox.open_commands(window, cx)))
    }

    fn open_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.setup.is_some() || self.composer.is_some() {
            return;
        }
        self.commands.return_focus = window.focused(cx);
        self.commands.open = true;
        self.commands.active = 0;
        self.commands.scroll.scroll_to_item(0);
        self.commands
            .input
            .update(cx, |input, cx| input.set_text(String::new(), cx));
        self.commands.input.read(cx).focus.focus(window);
    }
    fn available_commands(&self, cx: &App) -> Vec<(&'static str, Command)> {
        let selected = self.selected_mail();
        let busy = self.action_pending
            || self.sync_pending
            || self.snapshot.as_ref().is_some_and(|state| state.syncing);
        let snoozed = self.view == MailView::Snoozed;
        let pinned = selected.is_some_and(|mail| mail.pinned);
        let read = selected.is_some_and(|mail| !mail.unread);
        let query = self
            .commands
            .input
            .read(cx)
            .field
            .committed()
            .to_lowercase();
        let key_for = |action: InteractionAction| self.interaction.shortcut_label(action);
        [
            (
                "Selected email",
                vec![
                    ("Open", key_for(InteractionAction::Open), Run::Open),
                    (
                        if read {
                            "Mark as unread"
                        } else {
                            "Mark as read"
                        },
                        key_for(if read {
                            InteractionAction::Unread
                        } else {
                            InteractionAction::Read
                        }),
                        Run::Mail(if read {
                            MailAction::Unread
                        } else {
                            MailAction::Read
                        }),
                    ),
                    (
                        "Move to Inbox",
                        key_for(InteractionAction::Inbox),
                        Run::Mail(MailAction::Inbox),
                    ),
                    (
                        if pinned { "Unpin email" } else { "Pin email" },
                        key_for(InteractionAction::Pin),
                        Run::Mail(if pinned {
                            MailAction::Unpin
                        } else {
                            MailAction::Pin
                        }),
                    ),
                    ("Reply", key_for(InteractionAction::Reply), Run::Reply(false)),
                    (
                        "Forward message",
                        key_for(InteractionAction::ForwardMail),
                        Run::Reply(true),
                    ),
                    (
                        "Archive",
                        key_for(InteractionAction::Done),
                        Run::Mail(MailAction::Archive),
                    ),
                    (
                        if snoozed { "Unsnooze" } else { "Snooze" },
                        key_for(InteractionAction::Snooze),
                        Run::Mail(if snoozed {
                            MailAction::Unsnooze
                        } else {
                            MailAction::Snooze {
                                until: now_millis() + 3_600_000,
                            }
                        }),
                    ),
                    ("Move to Trash", String::new(), Run::Mail(MailAction::Trash)),
                ],
            ),
            (
                "Navigation",
                vec![
                    (
                        "New message",
                        key_for(InteractionAction::Compose),
                        Run::New,
                    ),
                    (
                        "Drafts",
                        key_for(InteractionAction::GoDrafts),
                        Run::Drafts,
                    ),
                    (
                        "Search all mail",
                        key_for(InteractionAction::Search),
                        Run::Search,
                    ),
                    ("Refresh", String::new(), Run::Sync),
                    ("Undo last action", String::new(), Run::Undo),
                ],
            ),
        ]
        .into_iter()
        .flat_map(|(group, commands)| {
            commands.into_iter().filter_map({
                let query = &query;
                move |(label, key, run)| {
                    let disabled = match run {
                        Run::Open | Run::Mail(_) | Run::Reply(_) if selected.is_none() => {
                            Some("Select an email first")
                        }
                        Run::Mail(_) if busy => Some("Wait for the current mail operation"),
                        Run::Mail(action)
                            if !self.view.allows(selected.unwrap(), action, now_millis()) =>
                        {
                            Some("Not available for this email in this view")
                        }
                        Run::Reply(forward)
                            if self.open != Some(self.selected)
                                || !self.reply_available(forward) =>
                        {
                            Some("Open the selected email first")
                        }
                        Run::Undo if self.undo.is_none() => Some("No action to undo"),
                        Run::Sync | Run::Undo if busy => {
                            Some("Wait for the current mail operation")
                        }
                        Run::New | Run::Drafts
                            if self
                                .snapshot
                                .as_ref()
                                .is_none_or(|state| state.accounts.is_empty()) =>
                        {
                            Some("Connect an account first")
                        }
                        _ => None,
                    };
                    let command = Command {
                        label,
                        key,
                        run,
                        disabled,
                    };
                    matches(&command, query).then_some((group, command))
                }
            })
        })
        .collect()
    }

    fn close_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commands.open = false;
        self.commands
            .return_focus
            .take()
            .unwrap_or_else(|| self.focus.clone())
            .focus(window);
        cx.notify();
    }

    fn run_command(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, command)) = self.available_commands(cx).into_iter().nth(index) else {
            return;
        };
        if command.disabled.is_some() {
            return;
        }
        self.close_commands(window, cx);
        match command.run {
            Run::Open => self.open_row(self.selected, cx),
            Run::Mail(MailAction::Trash) => {
                self.confirm_trash = self
                    .selected_mail()
                    .map(|mail| (mail.id.clone(), mail.account_id.clone()));
                self.mail_control_focus[5].focus(window);
            }
            Run::Mail(action) => self.act(action, cx),
            Run::Reply(forward) => self.compose_from_reader(forward, window, cx),
            Run::New => self.show_composer(window, cx),
            Run::Drafts => self.show_drafts(window, cx),
            Run::Search => self.search_input.read(cx).focus.focus(window),
            Run::Sync => self.start_sync(cx),
            Run::Undo => self.undo_action(cx),
        }
    }

    pub fn command_keys(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let key = &event.keystroke;
        let toggle = key.key == "k"
            && key.modifiers.secondary()
            && !key.modifiers.alt
            && !key.modifiers.shift;
        if self.commands.open
            && !toggle
            && !palette_navigation_key(&key.key, self.commands.input.read(cx).field.is_composing())
        {
            return false;
        }
        if !self.commands.open {
            if !toggle || self.setup.is_some() || self.composer.is_some() {
                return false;
            }
            self.open_commands(window, cx);
        } else if key.key == "escape" || toggle {
            self.close_commands(window, cx);
        } else if matches!(key.key.as_str(), "up" | "down" | "tab") {
            let commands = self.available_commands(cx);
            let count = commands.len();
            if count > 0 {
                self.commands.active = if key.key == "up" || key.modifiers.shift {
                    (self.commands.active + count - 1) % count
                } else {
                    (self.commands.active + 1) % count
                };
                let group_offset = usize::from(commands[0].0 != commands[self.commands.active].0);
                self.commands
                    .scroll
                    .scroll_to_item(self.commands.active + 1 + group_offset);
                cx.notify();
            }
        } else if key.key == "enter" {
            self.run_command(self.commands.active, window, cx);
        }
        cx.stop_propagation();
        true
    }

    pub fn command_palette(&self, cx: &mut Context<Self>) -> gpui::Stateful<Div> {
        let commands = self.available_commands(cx);
        let mut list = div()
            .id("commands-list")
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.commands.scroll)
            .flex()
            .flex_col()
            .gap_1();
        let mut previous = "";
        for (index, (group, command)) in commands.into_iter().enumerate() {
            if group != previous {
                list = list.child(
                    div()
                        .px_2()
                        .text_color(rgb(theme::palette().muted))
                        .child(group),
                );
                previous = group;
            }
            list = list.child(
                div()
                    .id(("command", index))
                    .px_2()
                    .py_1()
                    .rounded(px(theme::CONTROL_RADIUS))
                    .when(index == self.commands.active, |row| {
                        row.bg(rgb(theme::palette().selected))
                    })
                    .when(command.disabled.is_none(), |row| {
                        row.cursor_pointer()
                            .on_click(cx.listener(move |inbox, _, window, cx| {
                                inbox.run_command(index, window, cx)
                            }))
                    })
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(command.label)
                            .child(command.key),
                    )
                    .when_some(command.disabled, |row, reason| {
                        row.text_color(rgb(theme::palette().muted)).child(
                            div()
                                .font_family(theme::META_FONT)
                                .text_size(px(theme::META_SIZE))
                                .child(reason),
                        )
                    }),
            );
        }
        if previous.is_empty() {
            list = list.child("No matching commands");
        }
        div()
            .id("commands-overlay")
            .absolute()
            .inset_0()
            .occlude()
            .bg(gpui::rgba(theme::BACKDROP))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .w(px(theme::COMPOSE_WIDTH))
                    .max_w(relative(0.9))
                    .max_h(relative(0.75))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .rounded(px(theme::DIALOG_RADIUS))
                    .border_1()
                    .border_color(rgb(theme::palette().rule))
                    .bg(rgb(theme::palette().pane))
                    .map(theme::menu_shadow)
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("Commands"))
                    .child(self.commands.input.clone())
                    .child(list),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_leaves_printable_keys_and_active_composition_to_the_text_input() {
        for key in ["a", "space", "/", "left", "backspace"] {
            assert!(!palette_navigation_key(key, false));
        }
        for key in ["up", "down", "tab", "enter"] {
            assert!(palette_navigation_key(key, false));
            assert!(!palette_navigation_key(key, true));
        }
        assert!(palette_navigation_key("escape", false));
    }

    #[test]
    fn command_search_matches_multiple_words_and_shortcuts() {
        let command = Command {
            label: "Move to Inbox",
            key: "V".to_owned(),
            run: Run::Mail(MailAction::Inbox),
            disabled: Some("Select an email first"),
        };
        assert!(matches(&command, "inbox move"));
        assert!(matches(&command, "v inbox"));
        assert!(!matches(&command, "inbox trash"));
    }
}
