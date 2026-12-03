//! Screen color picker. Coordinates are physical pixels of the whole virtual desktop:
//! tao makes the process per-monitor-v2 DPI aware, so GetCursorPos, the mouse hook and
//! GDI screen reads all agree across monitors and scaling levels without conversion.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Pixels across the magnifier grid (odd, so there is a center pixel).
const N: i32 = 11;
/// Magnifier window size in logical px; must match tauri.conf.json.
const MAG_W: f64 = 136.0;
const MAG_H: f64 = 168.0;
/// Logical px between the cursor and the magnifier, so it never covers the pixels it reads.
const OFFSET: f64 = 24.0;

static PICKING: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static CLICK: Mutex<Option<POINT>> = Mutex::new(None);

#[derive(Clone, serde::Serialize)]
struct Frame {
    hex: String,
    /// N*N pixels, RGB, row-major.
    px: Vec<u8>,
}

pub fn esc() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

pub fn is_picking() -> bool {
    PICKING.load(SeqCst)
}

pub fn start(app: AppHandle) {
    if PICKING.swap(true, SeqCst) {
        return;
    }
    *CLICK.lock().unwrap() = None;
    let _ = app.global_shortcut().register(esc());
    let a = app.clone();
    std::thread::spawn(move || magnify_loop(a));
    std::thread::spawn(move || {
        let click = run_hook();
        PICKING.store(false, SeqCst);
        finish(&app, click);
    });
}

pub fn cancel() {
    post_quit();
}

fn post_quit() {
    let t = HOOK_THREAD.load(SeqCst);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

/// Installs a low-level mouse hook and pumps messages until the pick click finishes or Esc.
fn run_hook() -> Option<POINT> {
    unsafe {
        let hmod = GetModuleHandleW(None).ok().map(|h| h.into());
        let Ok(hook) = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hmod, 0) else {
            return None;
        };
        HOOK_THREAD.store(GetCurrentThreadId(), SeqCst);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {}
        HOOK_THREAD.store(0, SeqCst);
        let _ = UnhookWindowsHookEx(hook);
    }
    CLICK.lock().unwrap().take()
}

/// Swallows the left click so the app under the cursor never sees it.
/// Records the point on button-down and ends on button-up, so no orphan button-up leaks out.
unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        match w.0 as u32 {
            WM_LBUTTONDOWN => {
                let info = unsafe { &*(l.0 as *const MSLLHOOKSTRUCT) };
                *CLICK.lock().unwrap() = Some(info.pt);
                return LRESULT(1);
            }
            WM_LBUTTONUP if CLICK.lock().unwrap().is_some() => {
                post_quit();
                return LRESULT(1);
            }
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

fn magnify_loop(app: AppHandle) {
    let Some(mag) = app.get_webview_window("magnifier") else { return };
    let mut last = POINT { x: i32::MIN, y: i32::MIN };
    let mut shown = false;
    while is_picking() {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            if p != last {
                place(&app, &mag, p);
                last = p;
            }
            if let Some(px) = grab(p.x - N / 2, p.y - N / 2, N) {
                let c = (N * N / 2 * 3) as usize;
                let hex = hex(&px[c..c + 3]);
                let _ = app.emit_to("magnifier", "magnify", Frame { hex, px });
            }
            if !shown {
                let _ = mag.show();
                shown = true;
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

fn finish(app: &AppHandle, click: Option<POINT>) {
    let _ = app.global_shortcut().unregister(esc());
    let Some(mag) = app.get_webview_window("magnifier") else { return };
    let picked = click.and_then(|p| grab(p.x, p.y, 1));
    let Some(px) = picked else {
        let _ = mag.hide();
        return;
    };
    let hex = hex(&px);
    let _ = app.clipboard().write_text(hex.clone());
    let _ = app.emit_to("magnifier", "picked", hex);
    std::thread::sleep(Duration::from_millis(1200));
    if !is_picking() {
        let _ = mag.hide();
    }
}

fn hex(rgb: &[u8]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Moves the magnifier beside the cursor, flipping to the other side near a monitor edge.
fn place(app: &AppHandle, mag: &tauri::WebviewWindow, p: POINT) {
    let Ok(Some(m)) = app.monitor_from_point(p.x as f64, p.y as f64) else { return };
    let s = m.scale_factor();
    let (pos, size) = (m.position(), m.size());
    let (x, y) = beside(
        (p.x, p.y),
        (pos.x, pos.y, size.width as i32, size.height as i32),
        ((MAG_W * s) as i32, (MAG_H * s) as i32),
        (OFFSET * s) as i32,
    );
    let _ = mag.set_position(PhysicalPosition::new(x, y));
}

/// Top-left for a `size` box `off` px below-right of `cursor`, flipped left/up if it would leave `mon`.
fn beside(cursor: (i32, i32), mon: (i32, i32, i32, i32), size: (i32, i32), off: i32) -> (i32, i32) {
    let (cx, cy) = cursor;
    let (mx, my, mw, mh) = mon;
    let x = if cx + off + size.0 > mx + mw { cx - off - size.0 } else { cx + off };
    let y = if cy + off + size.1 > my + mh { cy - off - size.1 } else { cy + off };
    (x, y)
}

/// Reads an n×n block of screen pixels with its top-left at (x, y). Returns RGB bytes.
fn grab(x: i32, y: i32, n: i32) -> Option<Vec<u8>> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, n, n);
        let old = SelectObject(mem, bmp.into());
        let copied = BitBlt(mem, 0, 0, n, n, Some(screen), x, y, SRCCOPY).is_ok();
        SelectObject(mem, old); // GetDIBits needs the bitmap deselected
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: n,
                biHeight: -n, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (n * n * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, n as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        (copied && lines == n).then(|| buf.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn beside_flips_at_monitor_edges() {
        let mon = (1920, 0, 2560, 1440); // second monitor, right of the primary
        assert_eq!(beside((2000, 100), mon, (170, 210), 30), (2030, 130));
        assert_eq!(beside((4450, 100), mon, (170, 210), 30), (4250, 130));
        assert_eq!(beside((2000, 1400), mon, (170, 210), 30), (2030, 1160));
    }

    #[test]
    fn hex_is_uppercase_rrggbb() {
        assert_eq!(hex(&[255, 8, 171]), "#FF08AB");
    }
}
