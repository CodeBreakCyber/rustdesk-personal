//! Optional "no trace" mode: the client wipes its log directory at startup and
//! schedules a wipe for the moment it exits, so the machine keeps no record of
//! which IDs it talked to. Both sides need the option on; it is local config.

#[cfg(windows)]
use std::os::windows::process::CommandExt;

/// True when the option is on (default off).
fn enabled() -> bool {
    let key = base::config::keys::OPTION_ENABLE_NO_TRACE;
    hbb_common::config::option2bool(key, &crate::ui_interface::get_local_option(key.to_owned()))
}

/// Removes every file of the log directory. A missing directory is fine.
pub fn clear_logs() {
    let dir = hbb_common::config::Config::log_path();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            std::fs::remove_file(&path).ok();
        }
    }
}

/// Called once when the window starts.
pub fn on_start() {
    if enabled() {
        clear_logs();
    }
}

/// Called right before the client exits. The log file is still open, so a tiny
/// detached shell does the delete once this process is gone.
#[cfg(windows)]
pub fn on_exit() {
    if !enabled() {
        return;
    }
    let dir = hbb_common::config::Config::log_path();
    let script = format!(
        "ping -n 2 127.0.0.1 >nul & del /F /Q \"{}\\*.log\" >nul 2>&1",
        dir.to_string_lossy()
    );
    let _ = std::process::Command::new("cmd")
        .args(["/C", &script])
        .creation_flags(0x0800_0000 | 0x0000_0008) // CREATE_NO_WINDOW | DETACHED_PROCESS
        .spawn();
}

#[cfg(not(windows))]
pub fn on_exit() {}
