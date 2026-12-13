#[cfg(windows)]
pub const TRAY_CLOSE_OWNER: *const u16 = windows_sys::w!("Emc2.GpuiPreview.CloseOwner.v1");
#[cfg(windows)]
pub const TRAY_CLOSE_REJECTED: u32 = windows_sys::Win32::UI::WindowsAndMessaging::WM_APP + 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tray {
    #[default]
    Starting,
    OpenWhenReady,
    Hidden,
    Authorizing,
    Visible,
    ClosingWindow,
    Quitting,
}

#[derive(Clone, Copy, Debug)]
pub enum Event {
    ServiceReady,
    Open,
    Authorized,
    WindowClosed,
    CloseRejected,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Authorize,
    Launch,
    Focus,
    Revoke,
    RequestClose,
    Drain,
}

impl Tray {
    pub fn handle(&mut self, event: Event) -> Option<Action> {
        use Event::*;
        let (next, action) = match (*self, event) {
            (Self::Quitting, _) => return None,
            (Self::Visible, Quit) => (Self::ClosingWindow, Some(Action::RequestClose)),
            (Self::ClosingWindow, WindowClosed) => (Self::Quitting, Some(Action::Drain)),
            (Self::ClosingWindow, CloseRejected) => (Self::Visible, None),
            (Self::ClosingWindow, Open) => (Self::ClosingWindow, Some(Action::Focus)),
            (Self::ClosingWindow, _) => return None,
            (_, Quit) => (Self::Quitting, Some(Action::Drain)),
            (Self::Starting, Open) => (Self::OpenWhenReady, None),
            (Self::Starting, ServiceReady) => (Self::Hidden, None),
            (Self::OpenWhenReady, ServiceReady) | (Self::Hidden, Open) => {
                (Self::Authorizing, Some(Action::Authorize))
            }
            (Self::Authorizing, Authorized) => (Self::Visible, Some(Action::Launch)),
            (Self::Visible, Open) => (Self::Visible, Some(Action::Focus)),
            (Self::Visible, WindowClosed) => (Self::Hidden, Some(Action::Revoke)),
            _ => return None,
        };
        *self = next;
        action
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct IconRegistration {
    added: bool,
    retry_ticks: u8,
}

impl IconRegistration {
    pub const RETRY_TICKS: u8 = 4;

    pub fn is_added(&self) -> bool {
        self.added
    }

    pub fn record_add(&mut self, succeeded: bool) -> bool {
        self.added = succeeded;
        self.retry_ticks = 0;
        succeeded
    }

    /// Returns `true` when the caller should retry `NIM_ADD`.
    pub fn on_tick(&mut self) -> bool {
        if self.added {
            return false;
        }
        self.retry_ticks = self.retry_ticks.saturating_add(1);
        if self.retry_ticks >= Self::RETRY_TICKS {
            self.retry_ticks = 0;
            true
        } else {
            false
        }
    }

    pub fn on_modify_failed(&mut self) {
        self.added = false;
        self.retry_ticks = 0;
    }

    pub fn on_explorer_restart(&mut self) {
        self.added = false;
        self.retry_ticks = 0;
    }
}

/// Returns `true` when closing the window should immediately quit because no
/// tray icon is registered to reopen or quit the resident mail service.
pub fn should_quit_on_window_close(tray_before_close: Tray, icon_registered: bool) -> bool {
    tray_before_close == Tray::Visible && !icon_registered
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_reopen_and_focus_only_one_frontend() {
        let mut tray = Tray::default();
        assert_eq!(tray.handle(Event::ServiceReady), None);
        assert_eq!(tray, Tray::Hidden);
        assert_eq!(tray.handle(Event::Open), Some(Action::Authorize));
        assert_eq!(tray.handle(Event::Open), None);
        assert_eq!(tray.handle(Event::Authorized), Some(Action::Launch));
        assert_eq!(tray.handle(Event::Open), Some(Action::Focus));
        assert_eq!(tray.handle(Event::WindowClosed), Some(Action::Revoke));
        assert_eq!(tray.handle(Event::Open), Some(Action::Authorize));
    }

    #[test]
    fn early_open_waits_and_quit_cannot_reopen() {
        let mut tray = Tray::default();
        assert_eq!(tray.handle(Event::Open), None);
        assert_eq!(tray.handle(Event::ServiceReady), Some(Action::Authorize));
        assert_eq!(tray.handle(Event::Quit), Some(Action::Drain));
        assert_eq!(tray.handle(Event::Authorized), None);
        assert_eq!(tray.handle(Event::Open), None);
        assert_eq!(tray.handle(Event::Quit), None);
        assert_eq!(tray, Tray::Quitting);
    }

    #[test]
    fn quit_waits_for_window_close_and_keep_editing_cancels_quit() {
        let mut tray = Tray::Visible;
        assert_eq!(tray.handle(Event::Quit), Some(Action::RequestClose));
        assert_eq!(tray.handle(Event::Quit), None);
        assert_eq!(tray.handle(Event::CloseRejected), None);
        assert_eq!(tray, Tray::Visible);
        assert_eq!(tray.handle(Event::WindowClosed), Some(Action::Revoke));
        assert_eq!(tray.handle(Event::Open), Some(Action::Authorize));
        assert_eq!(tray.handle(Event::Authorized), Some(Action::Launch));
        assert_eq!(tray.handle(Event::Quit), Some(Action::RequestClose));
        assert_eq!(tray.handle(Event::WindowClosed), Some(Action::Drain));
        assert_eq!(tray, Tray::Quitting);
    }

    #[test]
    fn icon_registration_retries_on_cadence_and_recovers_after_failure() {
        let mut icon = IconRegistration::default();
        assert!(!icon.is_added());
        assert!(!icon.record_add(false));
        for _ in 0..IconRegistration::RETRY_TICKS - 1 {
            assert!(!icon.on_tick());
        }
        assert!(icon.on_tick());
        assert!(icon.record_add(true));
        assert!(icon.is_added());
        assert!(!icon.on_tick());

        icon.on_modify_failed();
        assert!(!icon.is_added());
        for _ in 0..IconRegistration::RETRY_TICKS - 1 {
            assert!(!icon.on_tick());
        }
        assert!(icon.on_tick());

        icon.record_add(true);
        icon.on_explorer_restart();
        assert!(!icon.is_added());
    }

    #[test]
    fn closing_window_without_tray_icon_quits_cleanly() {
        assert!(!should_quit_on_window_close(Tray::Visible, true));
        assert!(should_quit_on_window_close(Tray::Visible, false));
        assert!(!should_quit_on_window_close(Tray::ClosingWindow, false));

        let mut tray = Tray::Visible;
        let should_quit = should_quit_on_window_close(tray, false);
        assert_eq!(tray.handle(Event::WindowClosed), Some(Action::Revoke));
        assert!(should_quit);
        assert_eq!(tray.handle(Event::Quit), Some(Action::Drain));
        assert_eq!(tray, Tray::Quitting);
    }
}
