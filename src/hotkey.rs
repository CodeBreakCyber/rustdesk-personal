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
        um::winuser::{
            EnumWindows, GetForegroundWindow, GetWindowThreadProcessId, IsWindowVisible,
            SetForegroundWindow, ShowWindow, SW_HIDE, SW_SHOW,
        },
    };

    lazy_static::lazy_static! {
        /// Windows this hotkey hid, so it can put back exactly those.
        static ref HIDDEN: Mutex<Vec<isize>> = Mutex::new(Vec::new());
        /// Window that had the focus before hiding; it takes it back on show.
        static ref PREVIOUS: Mutex<isize> = Mutex::new(0);
    }

    #[derive(Default)]
    struct Collect {
        pid: u32,
        windows: Vec<HWND>,
    }

    unsafe extern "system" fn collect(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam as *mut Collect);
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, &mut pid);
        if pid == state.pid && IsWindowVisible(hwnd) != 0 {
            state.windows.push(hwnd);
        }
        TRUE
    }

    fn own_visible_windows() -> Vec<HWND> {
        let mut state = Collect {
            pid: unsafe { winapi::um::processthreadsapi::GetCurrentProcessId() },
            windows: Vec::new(),
        };
        unsafe {
            EnumWindows(Some(collect), &mut state as *mut Collect as LPARAM);
        }
        state.windows
    }

    /// Hides every visible window of the process; returns how many it hid.
    pub fn hide_all() -> usize {
        let windows = own_visible_windows();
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
                        // Nothing graceful to wait for: ending the process drops
                        // the session and the windows at once.
                        std::process::exit(0);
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
