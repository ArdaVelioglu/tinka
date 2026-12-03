//! Screen sessions: pick one pixel, or drag a region for its palette.
//! Coordinates are physical pixels of the whole virtual desktop: tao makes the process
//! per-monitor-v2 DPI aware, so GetCursorPos, the mouse hook and GDI screen reads all agree
//! across monitors and scaling levels without conversion.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Shortcut};
use windows::Win32::Foundation::{LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::palette::{palette, MAX_COLORS};

/// Pixels across the magnifier grid (odd, so there is a center pixel).
const N: i32 = 11;
/// Window sizes in logical px; must match tauri.conf.json.
const MAG: (f64, f64) = (136.0, 168.0);
const CARD: (f64, f64) = (184.0, 312.0);
/// Logical px between the cursor and the magnifier, so it never covers the pixels it reads.
const OFFSET: f64 = 24.0;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Pick,
    Region,
}

static ACTIVE: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD: AtomicU32 = AtomicU32::new(0);
static MODE: Mutex<Mode> = Mutex::new(Mode::Pick);
/// Where the left button went down, and where it came up.
static DOWN: Mutex<Option<POINT>> = Mutex::new(None);
static UP: Mutex<Option<POINT>> = Mutex::new(None);

#[derive(Clone, serde::Serialize)]
struct Frame {
    hex: String,
    /// N*N pixels, RGB, row-major.
    px: Vec<u8>,
}

pub fn esc() -> Shortcut {
    Shortcut::new(None, Code::Escape)
}

pub fn is_active() -> bool {
    ACTIVE.load(SeqCst)
}

/// Keeps a helper window out of every screen read, so it never shows up in a pick or palette.
/// This also hides it from screenshots and recorders. Dev builds skip it when
/// TINKA_ALLOW_CAPTURE=1, for documentation screenshots; release builds ignore the variable.
pub fn exclude_from_capture(w: &WebviewWindow) {
    if cfg!(debug_assertions) && std::env::var("TINKA_ALLOW_CAPTURE").is_ok_and(|v| v == "1") {
        return;
    }
    if let Ok(hwnd) = w.hwnd() {
        unsafe {
            let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
        }
    }
}

pub fn start(app: AppHandle, mode: Mode) {
    if ACTIVE.swap(true, SeqCst) {
        return;
    }
    *MODE.lock().unwrap() = mode;
    *DOWN.lock().unwrap() = None;
    *UP.lock().unwrap() = None;
    let _ = app.global_shortcut().register(esc());
    let a = app.clone();
    std::thread::spawn(move || follow_loop(a, mode));
    std::thread::spawn(move || {
        let done = run_hook();
        ACTIVE.store(false, SeqCst);
        finish(&app, mode, done);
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

/// Installs a low-level mouse hook and pumps messages until the click/drag ends or Esc.
/// Returns (down, up) points, or None when cancelled.
fn run_hook() -> Option<(POINT, POINT)> {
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
    Some((DOWN.lock().unwrap().take()?, UP.lock().unwrap().take()?))
}

/// Swallows the left button so the app under the cursor never sees it.
/// Records button-down and ends on button-up, so no orphan button-up leaks out.
unsafe extern "system" fn mouse_proc(code: i32, w: WPARAM, l: LPARAM) -> LRESULT {
    if code >= 0 {
        let pt = unsafe { (*(l.0 as *const MSLLHOOKSTRUCT)).pt };
        match w.0 as u32 {
            WM_LBUTTONDOWN => {
                *DOWN.lock().unwrap() = Some(pt);
                return LRESULT(1);
            }
            WM_LBUTTONUP if DOWN.lock().unwrap().is_some() => {
                *UP.lock().unwrap() = Some(pt);
                post_quit();
                return LRESULT(1);
            }
            _ => {}
        }
    }
    unsafe { CallNextHookEx(None, code, w, l) }
}

/// Keeps the magnifier beside the cursor and, while dragging a region, the selection rectangle on it.
fn follow_loop(app: AppHandle, mode: Mode) {
    let (Some(mag), Some(sel)) = (app.get_webview_window("magnifier"), app.get_webview_window("selection"))
    else {
        return;
    };
    let mut last = POINT { x: i32::MIN, y: i32::MIN };
    let mut shown = false;
    while is_active() {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_ok() {
            if p != last {
                place(&app, &mag, p, MAG);
                if mode == Mode::Region {
                    if let Some(d) = *DOWN.lock().unwrap() {
                        let (x, y, w, h) = rect(d, p);
                        let _ = sel.set_position(PhysicalPosition::new(x, y));
                        let _ = sel.set_size(PhysicalSize::new(w.max(1) as u32, h.max(1) as u32));
                        let _ = sel.show();
                    }
                }
                last = p;
            }
            if let Some(px) = grab(p.x - N / 2, p.y - N / 2, N, N) {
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

fn finish(app: &AppHandle, mode: Mode, done: Option<(POINT, POINT)>) {
    let _ = app.global_shortcut().unregister(esc());
    if let Some(sel) = app.get_webview_window("selection") {
        let _ = sel.hide();
    }
    let Some(mag) = app.get_webview_window("magnifier") else { return };
    let Some((down, up)) = done else {
        let _ = mag.hide();
        return;
    };
    match mode {
        Mode::Pick => {
            let Some(px) = grab(down.x, down.y, 1, 1) else {
                let _ = mag.hide();
                return;
            };
            let hex = hex(&px);
            let _ = app.clipboard().write_text(hex.clone());
            let _ = app.emit_to("magnifier", "picked", hex);
            std::thread::sleep(Duration::from_millis(1200));
            if !is_active() {
                let _ = mag.hide();
            }
        }
        Mode::Region => {
            let _ = mag.hide();
            let (x, y, w, h) = rect(down, up);
            if w < 2 || h < 2 {
                return; // a click, not a drag
            }
            if let Some(px) = grab(x, y, w, h) {
                show_card(app, up, &palette(&px, MAX_COLORS));
            }
        }
    }
}

/// Shows the result card with `colors` beside screen point `at`.
pub fn show_card(app: &AppHandle, at: POINT, colors: &[[u8; 3]]) {
    let Some(card) = app.get_webview_window("card") else { return };
    let hexes: Vec<String> = colors.iter().map(|c| hex(c)).collect();
    let _ = app.emit_to("card", "palette", hexes);
    place(app, &card, at, CARD);
    let _ = card.show();
    let _ = card.set_focus();
}

fn hex(rgb: &[u8]) -> String {
    format!("#{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// (x, y, w, h) of the rectangle spanned by two corners, inclusive of both.
fn rect(a: POINT, b: POINT) -> (i32, i32, i32, i32) {
    (a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs() + 1, (a.y - b.y).abs() + 1)
}

/// Moves `win` (logical `size`) beside the cursor, flipping to the other side near a monitor edge.
fn place(app: &AppHandle, win: &WebviewWindow, p: POINT, size: (f64, f64)) {
    let Ok(Some(m)) = app.monitor_from_point(p.x as f64, p.y as f64) else { return };
    let s = m.scale_factor();
    let (x, y) = beside(
        (p.x, p.y),
        area(&m),
        ((size.0 * s) as i32, (size.1 * s) as i32),
        (OFFSET * s) as i32,
    );
    let _ = win.set_position(PhysicalPosition::new(x, y));
}

/// (x, y, w, h) of a monitor's work area: the screen minus the taskbar.
fn area(m: &tauri::Monitor) -> (i32, i32, i32, i32) {
    let a = m.work_area();
    (a.position.x, a.position.y, a.size.width as i32, a.size.height as i32)
}

/// After the user drags `win` with the mouse: waits for the button to go up (Windows runs the
/// move itself), then moves the window back fully inside the work area of the monitor its
/// center is on. Coordinates are physical, so this holds at any scaling.
pub fn keep_on_screen(win: &WebviewWindow) {
    // The primary button, which is the physical right one when buttons are swapped.
    let button = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { VK_RBUTTON } else { VK_LBUTTON };
    for _ in 0..3000 {
        if unsafe { GetAsyncKeyState(button.0 as i32) } as u16 & 0x8000 == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    clamp_on_screen(win);
}

/// Moves the window fully inside the work area of the monitor its center is on.
pub fn clamp_on_screen(win: &WebviewWindow) {
    let (Ok(pos), Ok(size)) = (win.outer_position(), win.outer_size()) else { return };
    let (w, h) = (size.width as i32, size.height as i32);
    let center = ((pos.x + w / 2) as f64, (pos.y + h / 2) as f64);
    // Center off every monitor (dragged out of view): use the one it overlaps most, else the primary.
    let Some(m) = [win.monitor_from_point(center.0, center.1), win.current_monitor(), win.primary_monitor()]
        .into_iter()
        .find_map(|m| m.ok().flatten())
    else {
        return;
    };
    let (x, y) = clamp_into((pos.x, pos.y), (w, h), area(&m));
    if (x, y) != (pos.x, pos.y) {
        let _ = win.set_position(PhysicalPosition::new(x, y));
    }
}

/// Top-left that keeps a `size` box at `pos` fully inside `area`; top-left wins if it can't fit.
fn clamp_into(pos: (i32, i32), size: (i32, i32), area: (i32, i32, i32, i32)) -> (i32, i32) {
    let (ax, ay, aw, ah) = area;
    let x = pos.0.min(ax + aw - size.0).max(ax);
    let y = pos.1.min(ay + ah - size.1).max(ay);
    (x, y)
}

/// Top-left for a `size` box `off` px below-right of `cursor`, flipped left/up if it would leave `mon`.
fn beside(cursor: (i32, i32), mon: (i32, i32, i32, i32), size: (i32, i32), off: i32) -> (i32, i32) {
    let (cx, cy) = cursor;
    let (mx, my, mw, mh) = mon;
    let x = if cx + off + size.0 > mx + mw { cx - off - size.0 } else { cx + off };
    let y = if cy + off + size.1 > my + mh { cy - off - size.1 } else { cy + off };
    (x, y)
}

/// Reads a w×h block of screen pixels with its top-left at (x, y). Returns RGB bytes.
fn grab(x: i32, y: i32, w: i32, h: i32) -> Option<Vec<u8>> {
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let copied = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok();
        SelectObject(mem, old); // GetDIBits needs the bitmap deselected
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down rows
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut bi, DIB_RGB_COLORS);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        (copied && lines == h).then(|| buf.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect())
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

    #[test]
    fn clamp_keeps_box_inside_work_area() {
        let area = (1920, 0, 2560, 1392); // second monitor, taskbar at the bottom
        let size = (230, 390); // the card at 125%
        assert_eq!(clamp_into((2000, 100), size, area), (2000, 100)); // already inside
        assert_eq!(clamp_into((4400, 1300), size, area), (4250, 1002)); // off right and bottom
        assert_eq!(clamp_into((1800, -50), size, area), (1920, 0)); // off left (other monitor) and top
        assert_eq!(clamp_into((2000, 100), (3000, 2000), area), (1920, 0)); // too big: top-left wins
    }

    #[test]
    fn rect_from_any_drag_direction() {
        let p = |x, y| POINT { x, y };
        assert_eq!(rect(p(10, 20), p(40, 60)), (10, 20, 31, 41));
        assert_eq!(rect(p(40, 60), p(10, 20)), (10, 20, 31, 41));
        assert_eq!(rect(p(-100, 5), p(-90, 5)), (-100, 5, 11, 1));
    }
}
