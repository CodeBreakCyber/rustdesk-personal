//! Global Ctrl+Alt+R: shows or hides the client window without touching the
//! session, so a shared/completed session keeps running while the window is
//! away. It lives in the UI process, which means it still works with the tray
//! icon hidden (the tray runs as a separate process).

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

#[cfg(windows)]
fn pump() {
    use winapi::um::winuser::{
        GetMessageW, RegisterHotKey, MSG, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, WM_HOTKEY,
    };
    const HOTKEY_ID: i32 = 0x5244; // 'RD'
    const VK_R: u32 = 0x52; // 'R'
    unsafe {
        let registered = RegisterHotKey(
            std::ptr::null_mut(),
            HOTKEY_ID,
            (MOD_CONTROL | MOD_ALT | MOD_NOREPEAT) as u32,
            VK_R,
        );
        if registered == 0 {
            hbb_common::log::warn!("Failed to register the show/hide window hotkey");
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            if msg.message == WM_HOTKEY && msg.wParam as i32 == HOTKEY_ID {
                toggle();
            }
        }
    }
}

#[cfg(windows)]
fn toggle() {
    use base::config::keys;
    let key = keys::OPTION_ALLOW_SHOW_HOTKEY;
    if !hbb_common::config::option2bool(key, &crate::ui_interface::get_local_option(key.to_owned())) {
        return;
    }
    let event = serde_json::json!({ "name": "toggle_window" }).to_string();
    // Every window hears it; only the focused one acts, so the chord toggles
    // whichever RustDesk window is in front.
    for channel in crate::flutter::get_global_event_channels() {
        let _ = crate::flutter::push_global_event(&channel, event.clone());
    }
}
