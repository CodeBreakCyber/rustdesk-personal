//! Screenshots of the remote view taken on **this** machine.
//!
//! The peer-side capture (`ScreenshotRequest`) restarts the peer's video
//! pipeline: it refreshes the display and, when the peer encodes from the GPU,
//! drops to a software encoder and back. The remote user sees that as a flash.
//! With `allow-local-screenshot` on, the viewer grabs the pixels it is already
//! showing instead, so the peer receives nothing at all.

use hbb_common::{bail, ResultType};
use std::{path::PathBuf, sync::Mutex};

#[cfg(not(any(target_os = "android", target_os = "ios")))]
use base::message_proto::{Clipboard, ClipboardFormat};
#[cfg(not(any(target_os = "android", target_os = "ios")))]
use crate::clipboard::{update_clipboard, ClipboardSide};

/// Captures kept for the session panel; the oldest is dropped past this.
const MAX_SHOTS: usize = 20;

lazy_static::lazy_static! {
    /// Captures of this run, newest last. The files sit in a temporary
    /// directory that is emptied when the first capture of the run arrives.
    static ref SHOTS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
}

fn shots_dir() -> PathBuf {
    std::env::temp_dir().join("rustdesk_local_screenshots")
}

/// Map a rect laid out by Flutter (logical pixels of the view) onto the
/// window's client area (physical pixels) and clamp it into it.
#[cfg_attr(not(windows), allow(dead_code))]
fn map_to_client(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    view_width: f64,
    client_width: i32,
    client_height: i32,
) -> (i32, i32, i32, i32) {
    let scale = if view_width > 0.0 {
        client_width as f64 / view_width
    } else {
        1.0
    };
    let clamp_x = |v: f64| v.round().clamp(0.0, client_width as f64) as i32;
    let clamp_y = |v: f64| v.round().clamp(0.0, client_height as f64) as i32;
    let left = clamp_x(x * scale);
    let top = clamp_y(y * scale);
    let right = clamp_x((x + width) * scale);
    let bottom = clamp_y((y + height) * scale);
    (left, top, (right - left).max(0), (bottom - top).max(0))
}

/// `GetDIBits` hands back BGRA rows; PNG wants RGBA.
#[cfg_attr(not(windows), allow(dead_code))]
fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(bgra.len());
    for px in bgra.chunks_exact(4) {
        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
    }
    rgba
}

#[cfg_attr(not(windows), allow(dead_code))]
fn encode_png(width: u16, height: u16, rgba: &[u8]) -> ResultType<Vec<u8>> {
    let mut png = Vec::new();
    let mut encoder = repng::Options::smallest(width as _, height as _).build(&mut png)?;
    encoder.write(rgba)?;
    encoder.finish()?;
    Ok(png)
}

/// Capture the remote view and return the PNG.
///
/// `x`/`y`/`width`/`height` and `view_width`/`view_height` come from the
/// Flutter side in logical pixels; the foreground window's client area supplies
/// the physical scaling, so a DPI change needs no bookkeeping on the Dart side.
pub fn capture(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    view_width: f64,
    view_height: f64,
) -> ResultType<Vec<u8>> {
    #[cfg(windows)]
    {
        let _ = view_height;
        let (hwnd, client_width, client_height) = windows::foreground_client()?;
        let (left, top, w, h) = map_to_client(
            x,
            y,
            width,
            height,
            view_width,
            client_width,
            client_height,
        );
        if w <= 0 || h <= 0 {
            bail!("Nothing to capture, the window is not showing a remote view");
        }
        let (origin_x, origin_y) = windows::client_origin(hwnd)?;
        let bgra = windows::capture_rect(origin_x + left, origin_y + top, w, h)?;
        encode_png(w as u16, h as u16, &bgra_to_rgba(&bgra))
    }
    #[cfg(not(windows))]
    {
        let _ = (x, y, width, height, view_width, view_height);
        bail!("Local screenshots are only implemented on Windows")
    }
}

/// Capture, keep the file for the session panel and copy it to this machine's
/// clipboard. Returns the path of the stored PNG.
pub fn take(
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    view_width: f64,
    view_height: f64,
) -> ResultType<String> {
    let png = capture(x, y, width, height, view_width, view_height)?;
    let path = store(png.clone())?;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    copy_png(png);
    Ok(path.to_string_lossy().into_owned())
}

fn store(png: Vec<u8>) -> ResultType<PathBuf> {
    let dir = shots_dir();
    let mut shots = SHOTS.lock().unwrap();
    if shots.is_empty() {
        if dir.exists() {
            std::fs::remove_dir_all(&dir).ok();
        }
    }
    std::fs::create_dir_all(&dir)?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or_default();
    let path = dir.join(format!("screenshot_{stamp}.png"));
    std::fs::write(&path, png)?;
    shots.push(path.clone());
    while shots.len() > MAX_SHOTS {
        let old = shots.remove(0);
        std::fs::remove_file(old).ok();
    }
    Ok(path)
}

/// Captures of this run, newest first.
pub fn list() -> Vec<String> {
    SHOTS
        .lock()
        .unwrap()
        .iter()
        .rev()
        .filter(|p| p.exists())
        .map(|p| p.to_string_lossy().into_owned())
        .collect()
}

/// Put one of the stored captures back on the clipboard.
pub fn copy_path(path: &str) -> ResultType<()> {
    let png = std::fs::read(path)?;
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    copy_png(png);
    #[cfg(any(target_os = "android", target_os = "ios"))]
    let _ = png;
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn copy_png(png: Vec<u8>) {
    let clips = vec![Clipboard {
        compress: false,
        content: png.into(),
        format: ClipboardFormat::ImagePng.into(),
        ..Default::default()
    }];
    update_clipboard(clips, ClipboardSide::Client);
}

#[cfg(windows)]
mod windows {
    use hbb_common::{bail, ResultType};
    use std::mem::size_of;
    use winapi::{
        shared::windef::{HBITMAP, HDC, HWND, POINT, RECT},
        um::{
            processthreadsapi::GetCurrentProcessId,
            wingdi::{
                BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject,
                GetDIBits, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT,
                DIB_RGB_COLORS, RGBQUAD, SRCCOPY,
            },
            winuser::{ClientToScreen, GetClientRect, GetDC, GetForegroundWindow, GetWindowThreadProcessId, ReleaseDC},
        },
    };

    /// The window taking the keys must be ours, otherwise the rect Flutter
    /// measured belongs to a different window.
    pub fn foreground_client() -> ResultType<(HWND, i32, i32)> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                bail!("No foreground window");
            }
            let mut pid = 0;
            GetWindowThreadProcessId(hwnd, &mut pid);
            if pid != GetCurrentProcessId() {
                bail!("The focused window is not RustDesk");
            }
            let mut rect: RECT = std::mem::zeroed();
            if GetClientRect(hwnd, &mut rect) == 0 {
                bail!("Failed to read the window size");
            }
            Ok((hwnd, rect.right - rect.left, rect.bottom - rect.top))
        }
    }

    pub fn client_origin(hwnd: HWND) -> ResultType<(i32, i32)> {
        unsafe {
            let mut point = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut point) == 0 {
                bail!("Failed to locate the window on the screen");
            }
            Ok((point.x, point.y))
        }
    }

    /// Copy `width`x`height` screen pixels at (`x`, `y`) of the virtual desktop
    /// into a BGRA buffer, top-down.
    pub fn capture_rect(x: i32, y: i32, width: i32, height: i32) -> ResultType<Vec<u8>> {
        unsafe {
            let screen = GetDC(std::ptr::null_mut());
            if screen.is_null() {
                bail!("Failed to get the screen DC");
            }
            let mem = CreateCompatibleDC(screen);
            if mem.is_null() {
                ReleaseDC(std::ptr::null_mut(), screen);
                bail!("Failed to create a memory DC");
            }
            let bmp = CreateCompatibleBitmap(screen, width, height);
            if bmp.is_null() {
                DeleteDC(mem);
                ReleaseDC(std::ptr::null_mut(), screen);
                bail!("Failed to create a bitmap");
            }
            let copied = copy_bits(mem, screen, bmp, x, y, width, height);
            let data = if copied.is_ok() {
                read_bgra(mem, bmp, width, height)
            } else {
                Ok(Vec::new())
            };
            DeleteObject(bmp as _);
            DeleteDC(mem);
            ReleaseDC(std::ptr::null_mut(), screen);
            copied?;
            data
        }
    }

    unsafe fn copy_bits(
        mem: HDC,
        screen: HDC,
        bmp: HBITMAP,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
    ) -> ResultType<()> {
        let previous = SelectObject(mem, bmp as _);
        // CAPTUREBLT keeps layered windows, which is what a session window with
        // a custom frame is, in the copy.
        let ok = BitBlt(mem, 0, 0, width, height, screen, x, y, SRCCOPY | CAPTUREBLT);
        SelectObject(mem, previous);
        if ok == 0 {
            bail!("Failed to copy the screen area");
        }
        Ok(())
    }

    /// `GetDIBits` needs the bitmap out of the DC, which `copy_bits` guarantees.
    unsafe fn read_bgra(
        mem: HDC,
        bmp: HBITMAP,
        width: i32,
        height: i32,
    ) -> ResultType<Vec<u8>> {
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                // Negative height asks for top-down rows.
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                biSizeImage: 0,
                biXPelsPerMeter: 0,
                biYPelsPerMeter: 0,
                biClrUsed: 0,
                biClrImportant: 0,
            },
            bmiColors: [RGBQUAD {
                rgbBlue: 0,
                rgbGreen: 0,
                rgbRed: 0,
                rgbReserved: 0,
            }],
        };
        let mut bgra = vec![0u8; (width as usize) * (height as usize) * 4];
        let rows = GetDIBits(
            mem,
            bmp,
            0,
            height as u32,
            bgra.as_mut_ptr() as *mut _,
            &mut info as *mut BITMAPINFO,
            DIB_RGB_COLORS,
        );
        if rows == 0 {
            bail!("Failed to read the screen pixels");
        }
        Ok(bgra)
    }
}

#[cfg(test)]
mod tests {
    use super::{bgra_to_rgba, encode_png, map_to_client};

    #[test]
    fn converts_bgra_rows_to_rgba() {
        let bgra = [1u8, 2, 3, 0, 4, 5, 6, 0];
        assert_eq!(bgra_to_rgba(&bgra), vec![3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn maps_logical_rect_into_physical_client_area() {
        // 800x600 logical view on a 1600x1200 client area: 2x, DPI aware.
        assert_eq!(map_to_client(100.0, 50.0, 300.0, 200.0, 800.0, 1600, 1200), (200, 100, 600, 400));
    }

    #[test]
    fn clamps_rect_to_the_client_area() {
        // A canvas scrolled past the viewport, or a window shrunk under the
        // rect, must not read pixels outside the window.
        assert_eq!(map_to_client(-20.0, 10.0, 900.0, 700.0, 800.0, 800, 600), (0, 10, 800, 590));
        assert_eq!(map_to_client(700.0, 500.0, 300.0, 300.0, 800.0, 800, 600), (700, 500, 100, 100));
    }

    #[test]
    fn encodes_rgba_as_png() {
        let rgba = vec![255u8; 4 * 4 * 4];
        let png = encode_png(4, 4, &rgba).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    }
}
