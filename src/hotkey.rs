//! Global hotkeys of the client window:
//!
//! * Ctrl+Alt+R shows or hides the focused window. The session keeps running,
//!   so hiding is presentation only.
//! * Ctrl+Alt+Q closes the session and the application, with no dialog.
//!
//! They live in the UI process, which means they still work with the tray icon
//! hidden (the tray runs as a separate process).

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
    // 'R' toggles the window, 'Q' quits.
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
                        // First press hides the focused window, the next one brings
                        // back whatever ended up hidden.
                        static HIDDEN: std::sync::atomic::AtomicBool =
                            std::sync::atomic::AtomicBool::new(false);
                        let was_hidden = HIDDEN.fetch_xor(true, std::sync::atomic::Ordering::SeqCst);
                        fire_event("toggle_window", serde_json::json!({ "hide": !was_hidden }));
                    }
                }
                QUIT_ID => {
                    if keys_option("enable-quit-hotkey") {
                        fire_event("quit_app", serde_json::json!({}));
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

/// Every window hears the event; only the focused one hides, and the one that
/// ended up hidden shows itself again.
#[cfg(windows)]
fn fire_event(name: &str, mut extra: serde_json::Value) {
    if let Some(map) = extra.as_object_mut() {
        map.insert("name".to_owned(), serde_json::Value::String(name.to_owned()));
    }
    let event = extra.to_string();
    for channel in crate::flutter::get_global_event_channels() {
        let _ = crate::flutter::push_global_event(&channel, event.clone());
    }
}
