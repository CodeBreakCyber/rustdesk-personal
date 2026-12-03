//! Global hotkeys of the client window:
//!
//! * Ctrl+Alt+R shows or hides every top-level window of this process (the home
//!   window, a session window and the connection management window). The
//!   windows are hidden natively, so no window of the app can miss the event,
//!   and the session keeps running while they are away.
//! * Ctrl+Alt+Q closes the session and the application, with no dialog.
//!
//! Both live in the UI process and work with the tray icon hidden (the tray
//! runs as a separate process).

#[cfg(windows)]
pub fn start() {
    use std::sync::atomic::{AtomicBool, Ordering};
    static STARTED: AtomicBool = AtomicBool::new(false);
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(pump);
}

#[cfg(not(windows))]
pub fn start() {}

/// True while Ctrl+Alt+R is keeping the windows hidden, so a window created in
/// the meantime does not pop up on top of the user's work.
#[cfg(windows)]
pub fn windows_hidden() -> bool {
    win::is_hidden()
}

#[cfg(not(windows))]
pub fn windows_hidden() -> bool {
    false
}

#[cfg(windows)]
mod win {
    use std::sync::Mutex;
    use winapi::{
        shared::{
            minwindef::{BOOL, LPARAM, TRUE},
            windef::HWND,
        },
        um::{
            handleapi::CloseHandle,
            processthreadsapi::OpenProcess,
            winbase::QueryFullProcessImageNameW,
            winnt::PROCESS_QUERY_LIMITED_INFORMATION,
            winuser::{
                EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
                SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW,
            },
        },
    };

    lazy_static::lazy_static! {
        /// Windows this hotkey hid, so it can put back exactly those.
        static ref HIDDEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());
        /// Window that had the focus before hiding; it takes it back on show.
        static ref PREVIOUS: Mutex<isize> = Mutex::new(0);
        /// Directory of this executable, lowercased. A session window and the
        /// connection manager run in their own processes, so the directory, not
        /// the pid, is what identifies "our" windows.
        static ref OUR_DIR: String = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_string_lossy().to_lowercase()))
            .unwrap_or_default();
    }

    /// Directory of the executable of `pid`, lowercased.
    fn dir_of(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
            CloseHandle(handle);
            if ok == 0 {
                return None;
            }
            let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
            path.rsplit_once('\\').map(|(dir, _)| dir.to_owned())
        }
    }

    #[derive(Default)]
    struct Collect {
        windows: Vec<HWND>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut Collect);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if IsWindowVisible(hwnd) != 0 && dir_of(pid).as_deref() == Some(OUR_DIR.as_str()) {
            state.windows.push(hwnd);
        }
        TRUE
    }

    fn our_visible_windows() -> Vec<HWND> {
        let mut state = Collect::default();
        unsafe {
            EnumWindows(Some(collect), &mut state as *mut Collect as LPARAM);
        }
        state.windows
    }

    /// Hides every visible window of the process; returns how many it hid.
    pub fn hide_all() -> usize {
        let windows = our_visible_windows();
        let mut hidden = HIDDEN.lock().unwrap();
        hidden.clear();
        *PREVIOUS.lock().unwrap() = unsafe { GetForegroundWindow() as isize };
        for hwnd in windows {
            unsafe {
                ShowWindow(hwnd, SW_HIDE);
            }
            hidden.push(hwnd as isize);
        }
        hidden.len()
    }

    pub fn show_all() -> usize {
        let mut hidden = HIDDEN.lock().unwrap();
        for hwnd in hidden.drain(..) {
            unsafe {
                ShowWindow(hwnd as HWND, SW_SHOW);
            }
        }
        let previous = *PREVIOUS.lock().unwrap();
        if previous != 0 {
            unsafe {
                SetForegroundWindow(previous as HWND);
            }
        }
        hidden.len()
    }
    pub fn is_hidden() -> bool {
        !HIDDEN.lock().unwrap().is_empty()
    }

    /// Pids of the processes that own a window of this installation.
    fn our_pids() -> Vec<u32> {
        let mut pids = Vec::new();
        for hwnd in our_visible_windows() {
            let mut pid = 0;
            unsafe {
                GetWindowThreadProcessId(hwnd, &mut pid);
            }
            if pid != 0 && !pids.contains(&pid) {
                pids.push(pid);
            }
        }
        pids
    }

    /// Ends every UI process of this installation and this one with it. The
    /// service has no window, so it keeps running.
    pub fn quit_all() -> ! {
        use winapi::um::{processthreadsapi::TerminateProcess, winnt::PROCESS_TERMINATE};
        crate::no_trace::on_exit();
        // This process goes last, so every other one is really gone before the
        // loop is cut short by our own exit.
        let me = std::process::id();
        for pid in our_pids() {
            if pid == me {
                continue;
            }
            unsafe {
                let handle = OpenProcess(PROCESS_TERMINATE, 0, pid);
                if !handle.is_null() {
                    TerminateProcess(handle, 0);
                    CloseHandle(handle);
                }
            }
        }
        std::process::exit(0)
    }
}

#[cfg(windows)]
fn pump() {
    use winapi::um::winuser::{
        GetMessageW, RegisterHotKey, MSG, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, WM_HOTKEY,
    };
    // 'R' toggles the windows, 'Q' quits.
    const TOGGLE_ID: i32 = 0x5244;
    const QUIT_ID: i32 = 0x5144;
    const VK_R: u32 = 0x52;
    const VK_Q: u32 = 0x51;
    unsafe {
        let modifiers = (MOD_CONTROL | MOD_ALT | MOD_NOREPEAT) as u32;
        if RegisterHotKey(std::ptr::null_mut(), TOGGLE_ID, modifiers, VK_R) == 0 {
            hbb_common::log::warn!("Failed to register the show/hide window hotkey");
        }
        if RegisterHotKey(std::ptr::null_mut(), QUIT_ID, modifiers, VK_Q) == 0 {
            hbb_common::log::warn!("Failed to register the quit hotkey");
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message != WM_HOTKEY {
                continue;
            }
            match msg.wParam as i32 {
                TOGGLE_ID => {
                    if keys_option("enable-window-hotkey") {
                        if win::is_hidden() {
                            win::show_all();
                        } else {
                            win::hide_all();
                        }
                    }
                }
                QUIT_ID => {
                    if keys_option("enable-quit-hotkey") {
                        // Each window closes its session the normal way first, so
                        // the peer sees a clean disconnect and nothing tries to
                        // reconnect; the kill below only guarantees no process of
                        // the installation survives.
                        send_event("quit_app");
                        std::thread::sleep(std::time::Duration::from_millis(1500));
                        win::quit_all();
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(windows)]
fn keys_option(key: &str) -> bool {
    hbb_common::config::option2bool(key, &crate::ui_interface::get_local_option(key.to_owned()))
}

/// Sends `name` to every window of this installation.
#[cfg(windows)]
fn send_event(name: &str) {
    let event = serde_json::json!({ "name": name }).to_string();
    for channel in crate::flutter::get_global_event_channels() {
        let _ = crate::flutter::push_global_event(&channel, event.clone());
    }
}
