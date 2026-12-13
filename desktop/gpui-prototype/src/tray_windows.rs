use emc2_gpui_prototype::{
    profile_access::ProfileLock,
    tray_lifecycle::{
        Action, Event, IconRegistration, TRAY_CLOSE_OWNER, TRAY_CLOSE_REJECTED, Tray,
        should_quit_on_window_close,
    },
};
use std::{
    error::Error,
    ffi::OsStr,
    fs,
    io::{self, BufRead, BufReader, Write},
    os::windows::{ffi::OsStrExt, process::CommandExt},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicU32, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_CLASS_ALREADY_EXISTS, GetLastError, HANDLE, HWND,
        LPARAM, LRESULT, POINT, WPARAM,
    },
    Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom},
    System::{
        LibraryLoader::GetModuleHandleW,
        Threading::{CREATE_NO_WINDOW, CreateMutexW},
    },
    UI::{
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
            Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use zeroize::Zeroizing;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const CLASS: *const u16 = windows_sys::w!("Emc2.GpuiPreview.Tray.v1");
const MUTEX: *const u16 = windows_sys::w!("Local\\Emc2.GpuiPreview.Tray.v1");
const TRAY_CLICK: u32 = WM_APP + 1;
const OPEN: u32 = WM_APP + 2;
const QUIT: u32 = WM_APP + 3;
const EXPLORER_RESTART: u32 = WM_APP + 4;
const TRAY_INPUT: u32 = WM_APP + 5;
const TICK: usize = 1;
const EMBEDDED_ICON_PNG: &[u8] = include_bytes!("../../../build/icon.png");
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain([0]).collect()
}

fn random() -> io::Result<Zeroizing<[u8; 32]>> {
    let mut bytes = Zeroizing::new([0; 32]);
    let status = unsafe {
        BCryptGenRandom(
            null_mut(),
            bytes.as_mut_ptr(),
            32,
            BCRYPT_USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other(
            "Windows could not generate a preview secret.",
        ));
    }
    Ok(bytes)
}

fn token() -> io::Result<Zeroizing<String>> {
    Ok(Zeroizing::new(
        random()?.iter().map(|byte| format!("{byte:02x}")).collect(),
    ))
}

struct Instance(HANDLE);

impl Instance {
    fn start() -> Result<Option<Self>> {
        let (mutex, exists) = unsafe {
            let mutex = CreateMutexW(null(), 0, MUTEX);
            (mutex, GetLastError() == ERROR_ALREADY_EXISTS)
        };
        if mutex.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        let instance = Self(mutex);
        if !exists {
            return Ok(Some(instance));
        }
        for _ in 0..50 {
            unsafe {
                let window = FindWindowW(CLASS, null());
                if !window.is_null() {
                    let mut pid = 0;
                    GetWindowThreadProcessId(window, &mut pid);
                    AllowSetForegroundWindow(pid);
                    if PostMessageW(window, OPEN, 0, 0) != 0 {
                        return Ok(None);
                    }
                }
            }
            thread::sleep(Duration::from_millis(100));
        }
        Err("The existing GPUI tray did not respond. Quit it before starting a new preview.".into())
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

struct Config {
    service: PathBuf,
    work_dir: PathBuf,
    icon: PathBuf,
    frontend: PathBuf,
    preferences: PathBuf,
    profile: PathBuf,
}

impl Config {
    fn from_args() -> Result<Self> {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        let profile = match args.as_slice() {
            [] => default_desktop_profile()?,
            [flag] if flag.to_str() == Some("--profile") => default_desktop_profile()?,
            [flag, path] if flag.to_str() == Some("--profile") && Path::new(path).is_absolute() => {
                PathBuf::from(path)
            }
            _ => {
                return Err("Usage: Emc2-GPUI.exe [--profile [path]]".into());
            }
        };
        let exe_dir = std::env::current_exe()?
            .parent()
            .ok_or("Could not resolve the Emc² GPUI installation directory.")?
            .to_path_buf();
        let service = exe_dir.join("emc2-mail-service.exe");
        let frontend = exe_dir.join("emc2-gpui-prototype.exe");
        let icon = exe_dir.join("icon.ico");
        if !service.is_file() || !frontend.is_file() {
            return Err("Emc² GPUI installation is incomplete. Reinstall Emc² GPUI.".into());
        }
        let local_data = std::env::var_os("LOCALAPPDATA")
            .filter(|value| Path::new(value).is_absolute())
            .ok_or("The Windows local app data directory is unavailable.")?;
        Ok(Self {
            service,
            work_dir: exe_dir,
            icon,
            frontend,
            preferences: PathBuf::from(local_data)
                .join("Emc2 GPUI Preview")
                .join("remote-images"),
            profile,
        })
    }
}

fn default_desktop_profile() -> Result<PathBuf> {
    let app_data = std::env::var_os("APPDATA")
        .filter(|value| Path::new(value).is_absolute())
        .ok_or("The Windows roaming app data directory is unavailable.")?;
    Ok(PathBuf::from(app_data).join("Emc²"))
}

enum Reply {
    Ready(u16),
    Authorized,
}

struct Service {
    child: Child,
    input: Option<ChildStdin>,
    replies: Receiver<Reply>,
    _lock: ProfileLock,
}

impl Service {
    fn start(config: &Config) -> Result<Self> {
        let profile = &config.profile;
        fs::create_dir_all(profile)?;
        let path = profile.canonicalize()?;
        let lock = ProfileLock::acquire(&path)?;
        let key = Zeroizing::new(lock.resolve_or_create_install_key()?.as_str().to_owned());
        let port = 32145u16;
        let data_dir = path.join("mail");
        let config_path = path.join("settings.env");
        let static_dir = path.join("no-preview-web-assets");
        let origin = format!("http://127.0.0.1:{port}");
        let mut child = Command::new(&config.service)
            .current_dir(&config.work_dir)
            .env("MAIL_DATA_KEY", key.as_str())
            .env("MAIL_DATA_DIR", &data_dir)
            .env("MAIL_CONFIG_PATH", &config_path)
            .env("MAIL_STATIC_DIR", &static_dir)
            .env("MAIL_DESKTOP_TOKEN", token()?.as_str())
            .env("MAIL_DESKTOP_SIDECAR", "1")
            .env("MAIL_DESKTOP_TRAY", "1")
            .env("SERVER_PORT", port.to_string())
            .env("APP_URL", &origin)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()?;
        let input = child.stdin.take();
        let output = child.stdout.take().unwrap();
        let errors = child.stderr.take().unwrap();
        let (sender, replies) = mpsc::channel();
        let ready_sender = sender.clone();
        let expected_banner = format!("Server running at `{origin}`.");
        thread::spawn(move || {
            let mut notified = false;
            for line in BufReader::new(errors)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if !notified && line.trim().starts_with(&expected_banner) {
                    notified = true;
                    let _ = ready_sender.send(Reply::Ready(port));
                }
            }
        });
        thread::spawn(move || {
            for line in BufReader::new(output)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if line.trim() == "PROFILE_SESSION" && sender.send(Reply::Authorized).is_err() {
                    break;
                }
            }
        });
        let service = Self {
            child,
            input,
            replies,
            _lock: lock,
        };
        service._lock.keep_locked_in(&service.child)?;
        Ok(service)
    }

    fn tell(&mut self, operation: &str, token: &str) -> io::Result<()> {
        writeln!(
            self.input
                .as_mut()
                .ok_or_else(|| io::Error::other("Mail service is stopping."))?,
            "{operation} {token}"
        )
    }

    fn drain(&mut self) {
        self.input.take();
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        self.drain();
        let _ = self.child.wait();
    }
}

struct Host {
    hwnd: HWND,
    config: Config,
    service: Service,
    tray: Tray,
    port: u16,
    window: Option<Child>,
    close_posted: bool,
    pending_token: Option<Zeroizing<String>>,
    deadline: Option<Instant>,
}

impl Host {
    fn event(&mut self, event: Event) -> Result<()> {
        match self.tray.handle(event) {
            Some(Action::Authorize) => {
                let token = token()?;
                self.service.tell("SESSION", &token)?;
                self.pending_token = Some(token);
                self.deadline = Some(Instant::now() + Duration::from_secs(10));
            }
            Some(Action::Launch) => {
                let token = self
                    .pending_token
                    .take()
                    .ok_or("No window session was prepared.")?;
                self.deadline = None;
                let child = Command::new(&self.config.frontend)
                    .current_dir(&self.config.work_dir)
                    .env_remove("MAIL_DATA_KEY")
                    .env("MAIL_DESKTOP_TOKEN", token.as_str())
                    .env("EMC2_PROTOTYPE_PORT", self.port.to_string())
                    .env("EMC2_PREVIEW_IMAGE_PREF", &self.config.preferences)
                    .env("EMC2_PROTOTYPE_TITLE", "Emc²")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .creation_flags(CREATE_NO_WINDOW)
                    .spawn()?;
                unsafe { AllowSetForegroundWindow(child.id()) };
                self.window = Some(child);
                self.close_posted = false;
            }
            Some(Action::Focus) => {
                if let Some(child) = &self.window {
                    let window = find_frontend(child.id());
                    if !window.is_null() {
                        unsafe {
                            if IsIconic(window) != 0 {
                                ShowWindowAsync(window, SW_RESTORE);
                            }
                            SetForegroundWindow(window);
                        }
                    }
                }
            }
            Some(Action::Revoke) => self.service.tell("REVOKE", token()?.as_str())?,
            Some(Action::RequestClose) => self.request_close(),
            Some(Action::Drain) => {
                self.pending_token.take();
                self.deadline = None;
                self.service.drain();
            }
            None => {}
        }
        Ok(())
    }

    fn request_close(&mut self) {
        if self.close_posted {
            return;
        }
        let Some(child) = &self.window else { return };
        let window = find_frontend(child.id());
        if window.is_null() {
            return;
        }
        unsafe {
            if SetPropW(window, TRAY_CLOSE_OWNER, self.hwnd) != 0 {
                if IsIconic(window) != 0 {
                    ShowWindowAsync(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
                self.close_posted = PostMessageW(window, WM_CLOSE, 0, 0) != 0;
                if !self.close_posted {
                    RemovePropW(window, TRAY_CLOSE_OWNER);
                }
            }
        }
    }

    fn close_rejected(&mut self, pid: u32) -> Result<()> {
        if self.close_posted && self.window.as_ref().is_some_and(|child| child.id() == pid) {
            self.close_posted = false;
            self.event(Event::CloseRejected)?;
        }
        Ok(())
    }

    fn stop_frontend(&mut self) {
        if let Some(mut child) = self.window.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    fn reap_window(&mut self, shell: &mut Shell) -> Result<()> {
        if let Some(window) = &mut self.window {
            if window.try_wait()?.is_some() {
                self.window.take();
                let tray_before_close = self.tray;
                let has_tray_icon = shell.icon.is_added() || shell.add_icon();
                self.event(Event::WindowClosed)?;
                if should_quit_on_window_close(tray_before_close, has_tray_icon) {
                    self.event(Event::Quit)?;
                }
            }
        }
        Ok(())
    }

    fn tick(&mut self, shell: &mut Shell) -> Result<bool> {
        shell.ensure_icon();
        if let Some(status) = self.service.child.try_wait()? {
            if self.tray != Tray::Quitting || !status.success() {
                return Err(
                    "The preview mail service stopped. For an existing profile, check that Electron is closed and port 32145 is free.".into(),
                );
            }
            self.reap_window(shell)?;
            return Ok(self.window.is_some());
        }
        self.reap_window(shell)?;
        if self.tray == Tray::ClosingWindow {
            self.request_close();
        }
        while let Ok(reply) = self.service.replies.try_recv() {
            match reply {
                Reply::Ready(port) => {
                    self.port = port;
                    self.deadline = None;
                    self.event(Event::ServiceReady)?;
                    let _ = writeln!(io::stdout(), "PROFILE_READY {port}");
                }
                Reply::Authorized => self.event(Event::Authorized)?,
            }
        }
        if self
            .deadline
            .is_some_and(|deadline| Instant::now() >= deadline)
        {
            return Err("The preview mail service did not respond in time.".into());
        }
        Ok(true)
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        self.service.drain();
        self.stop_frontend();
    }
}

fn find_frontend(pid: u32) -> HWND {
    unsafe extern "system" fn found(hwnd: HWND, param: LPARAM) -> i32 {
        let found = unsafe { &mut *(param as *mut (u32, HWND)) };
        let mut pid = 0;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid == found.0 && IsWindowVisible(hwnd) != 0 && GetWindow(hwnd, GW_OWNER).is_null() {
                found.1 = hwnd;
                return 0;
            }
        }
        1
    }
    let mut match_pid = (pid, null_mut());
    unsafe { EnumWindows(Some(found), (&mut match_pid as *mut (u32, HWND)) as LPARAM) };
    match_pid.1
}

unsafe extern "system" fn default_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == TRAY_CLICK {
        unsafe { PostMessageW(hwnd, TRAY_INPUT, w, l) };
        return 0;
    }
    if msg == WM_CLOSE || msg == TASKBAR_CREATED.load(Ordering::Relaxed) && msg != 0 {
        let event = if msg == WM_CLOSE {
            QUIT
        } else {
            EXPLORER_RESTART
        };
        unsafe { PostMessageW(hwnd, event, 0, 0) };
        return 0;
    }
    unsafe { DefWindowProcW(hwnd, msg, w, l) }
}

fn tray_icon_dimensions() -> (i32, i32) {
    let width = unsafe { GetSystemMetrics(SM_CXSMICON) };
    let height = unsafe { GetSystemMetrics(SM_CYSMICON) };
    (
        if width > 0 { width } else { 16 },
        if height > 0 { height } else { 16 },
    )
}

fn load_embedded_icon(png: &[u8], width: i32, height: i32) -> HICON {
    let Ok(len) = u32::try_from(png.len()) else {
        return null_mut();
    };
    unsafe {
        CreateIconFromResourceEx(
            png.as_ptr(),
            len,
            1,
            0x0003_0000,
            width,
            height,
            LR_DEFAULTCOLOR,
        )
    }
}

fn load_tray_icon(icon_path: &Path) -> HICON {
    let (width, height) = tray_icon_dimensions();
    unsafe {
        let mut icon = LoadImageW(
            null_mut(),
            wide(icon_path).as_ptr(),
            IMAGE_ICON,
            width,
            height,
            LR_LOADFROMFILE,
        );
        if icon.is_null() {
            icon = load_embedded_icon(EMBEDDED_ICON_PNG, width, height);
        }
        if icon.is_null() {
            icon = CopyIcon(LoadIconW(null_mut(), IDI_APPLICATION));
        }
        icon
    }
}

struct Shell {
    data: NOTIFYICONDATAW,
    icon: IconRegistration,
}

impl Shell {
    fn new(icon_path: &Path, title: &str) -> Result<Self> {
        unsafe {
            let module = GetModuleHandleW(null());
            let taskbar_created = RegisterWindowMessageW(windows_sys::w!("TaskbarCreated"));
            TASKBAR_CREATED.store(taskbar_created, Ordering::Relaxed);
            if RegisterClassW(&WNDCLASSW {
                hInstance: module,
                lpszClassName: CLASS,
                lpfnWndProc: Some(default_proc),
                ..Default::default()
            }) == 0
                && GetLastError() != ERROR_CLASS_ALREADY_EXISTS
            {
                return Err(io::Error::last_os_error().into());
            }
            let window = CreateWindowExW(
                0,
                CLASS,
                null(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            if taskbar_created != 0 {
                ChangeWindowMessageFilterEx(window, taskbar_created, MSGFLT_ALLOW, null_mut());
            }
            let icon = load_tray_icon(icon_path);
            let mut shell = Self {
                data: NOTIFYICONDATAW {
                    cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                    hWnd: window,
                    uID: 1,
                    uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                    uCallbackMessage: TRAY_CLICK,
                    hIcon: icon,
                    ..Default::default()
                },
                icon: IconRegistration::default(),
            };
            shell.set_tip(&format!("{title} — Starting"), false);
            shell.add_icon();
            if SetTimer(window, TICK, 250, None) == 0 {
                let error = io::Error::last_os_error();
                return Err(format!("Could not start the Emc² desktop timer: {error}").into());
            }
            Ok(shell)
        }
    }

    fn add_icon(&mut self) -> bool {
        if self.data.hIcon.is_null() {
            return self.icon.record_add(false);
        }
        let added = unsafe { Shell_NotifyIconW(NIM_ADD, &self.data) != 0 };
        self.icon.record_add(added)
    }

    fn ensure_icon(&mut self) {
        if self.icon.on_tick() {
            self.add_icon();
        }
    }

    fn set_tip(&mut self, tip: &str, update: bool) {
        self.data.szTip.fill(0);
        for (target, unit) in self.data.szTip.iter_mut().take(127).zip(tip.encode_utf16()) {
            *target = unit;
        }
        if !update {
            return;
        }
        if self.icon.is_added() {
            if unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data) } == 0 {
                self.icon.on_modify_failed();
                self.add_icon();
            }
        } else {
            self.add_icon();
        }
    }

    fn menu(&self, quitting: bool) -> Option<Event> {
        unsafe {
            let handle = CreatePopupMenu();
            if handle.is_null() {
                return None;
            }
            let flags = MF_STRING | if quitting { MF_GRAYED } else { 0 };
            AppendMenuW(handle, flags, 1, windows_sys::w!("Open"));
            AppendMenuW(handle, flags, 2, windows_sys::w!("Quit"));
            let mut point = POINT::default();
            GetCursorPos(&mut point);
            SetForegroundWindow(self.data.hWnd);
            let command = TrackPopupMenu(
                handle,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                point.x,
                point.y,
                0,
                self.data.hWnd,
                null(),
            );
            PostMessageW(self.data.hWnd, WM_NULL, 0, 0);
            DestroyMenu(handle);
            match command {
                1 => Some(Event::Open),
                2 => Some(Event::Quit),
                _ => None,
            }
        }
    }
}

impl Drop for Shell {
    fn drop(&mut self) {
        unsafe {
            KillTimer(self.data.hWnd, TICK);
            if self.icon.is_added() {
                Shell_NotifyIconW(NIM_DELETE, &self.data);
            }
            if !self.data.hIcon.is_null() {
                DestroyIcon(self.data.hIcon);
            }
            DestroyWindow(self.data.hWnd);
        }
    }
}

pub fn show_error(error: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(error).as_ptr(),
            windows_sys::w!("Emc²"),
            MB_OK | MB_ICONERROR,
        );
    }
}

pub fn run() -> Result<()> {
    let Some(_instance) = Instance::start()? else {
        return Ok(());
    };
    let config = Config::from_args()?;
    emc2_gpui_prototype::windows_app_id::set_process()?;
    let title = "Emc²";
    let mut shell = Shell::new(&config.icon, title)?;
    let service = Service::start(&config)?;
    let mut host = Host {
        hwnd: shell.data.hWnd,
        config,
        service,
        tray: Tray::OpenWhenReady,
        port: 0,
        window: None,
        close_posted: false,
        pending_token: None,
        deadline: Some(Instant::now() + Duration::from_secs(30)),
    };
    loop {
        let mut message = MSG::default();
        let received = unsafe { GetMessageW(&mut message, null_mut(), 0, 0) };
        if received <= 0 {
            if received < 0 {
                return Err(io::Error::last_os_error().into());
            }
            break;
        }
        let was_quitting = host.tray == Tray::Quitting;
        let was_ready = host.port != 0;
        let event = match (message.message, message.lParam as u32) {
            (WM_TIMER, _) if message.wParam == TICK => {
                if !host.tick(&mut shell)? {
                    break;
                }
                None
            }
            (TRAY_INPUT, WM_LBUTTONUP) | (TRAY_INPUT, WM_LBUTTONDBLCLK) | (OPEN, _) => {
                Some(Event::Open)
            }
            (TRAY_INPUT, WM_RBUTTONUP) | (TRAY_INPUT, WM_CONTEXTMENU) => shell.menu(was_quitting),
            (QUIT, _) => Some(Event::Quit),
            (TRAY_CLOSE_REJECTED, _) => {
                host.close_rejected(message.wParam as u32)?;
                None
            }
            (EXPLORER_RESTART, _) => {
                shell.icon.on_explorer_restart();
                shell.add_icon();
                None
            }
            _ => {
                unsafe {
                    TranslateMessage(&message);
                    DispatchMessageW(&message);
                }
                None
            }
        };
        if let Some(event) = event {
            if matches!(event, Event::Open) {
                host.reap_window(&mut shell)?;
            }
            host.event(event)?;
        }
        if !was_quitting && host.tray == Tray::Quitting {
            shell.set_tip(&format!("{title} — Finishing mail"), true);
        } else if !was_ready && host.port != 0 && !was_quitting {
            shell.set_tip(title, true);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_tray_icon_falls_back_to_embedded_icon() {
        let directory = tempfile::tempdir().unwrap();
        let shell = Shell::new(&directory.path().join("missing.ico"), "Emc²").unwrap();
        assert!(!shell.data.hIcon.is_null());
    }

    #[test]
    fn embedded_png_decodes_to_a_valid_hicon() {
        let (width, height) = tray_icon_dimensions();
        let icon = load_embedded_icon(EMBEDDED_ICON_PNG, width, height);
        assert!(!icon.is_null());
        unsafe { DestroyIcon(icon) };
    }
}
