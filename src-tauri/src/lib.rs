mod hotkey;
mod palette;
mod screen;

use screen::Mode;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, PhysicalPosition, WindowEvent};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::ShortcutState;

/// Hotkey: close an open result card; otherwise show the wheel at the cursor, or hide it.
fn toggle_wheel(app: &AppHandle) {
    if screen::is_active() {
        return;
    }
    if let Some(card) = app.get_webview_window("card") {
        if card.is_visible().unwrap_or(false) {
            let _ = card.hide();
            return;
        }
    }
    if let Some(w) = app.get_webview_window("main") {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
            return;
        }
    }
    show_wheel(app, false);
}

/// Shows the wheel centered on the cursor. From the tray the cursor is on the taskbar, so
/// `clamp` pulls the wheel up into the work area; the hotkey keeps the plain placement.
fn show_wheel(app: &AppHandle, clamp: bool) {
    if screen::is_active() {
        return;
    }
    let Some(w) = app.get_webview_window("main") else { return };
    if let (Ok(p), Ok(size)) = (app.cursor_position(), w.outer_size()) {
        let x = p.x as i32 - size.width as i32 / 2;
        let y = p.y as i32 - size.height as i32 / 2;
        let _ = w.set_position(PhysicalPosition::new(x, y));
        if clamp {
            screen::clamp_on_screen(&w);
        }
    }
    let _ = w.show();
    let _ = w.set_focus();
}

fn show_settings(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.center();
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// Tray icon: left click or "Open wheel" shows the wheel; "Quit" is the only way to exit.
fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open wheel", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    // shortcut: one 32 px image that Windows scales to the tray size; ship an ICO with 16/20/24 if it blurs.
    let icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray/32x32.png"))?;
    TrayIconBuilder::with_id("tinka")
        .icon(icon)
        .tooltip(hotkey::tooltip())
        .menu(&Menu::with_items(app, &[&open, &settings, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| match e.id.as_ref() {
            "open" => show_wheel(app, true),
            "settings" => show_settings(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                show_wheel(t.app_handle(), true);
            }
        })
        .build(app)?;
    Ok(())
}

fn start(app: AppHandle, mode: Mode) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    screen::start(app, mode);
}

#[tauri::command]
fn start_picker(app: AppHandle) {
    start(app, Mode::Pick);
}

#[tauri::command]
fn start_region(app: AppHandle) {
    start(app, Mode::Region);
}

/// Shown in the wheel when several files were given and only the first image is used.
const FIRST_ONLY: &str = "Using first image only";

/// Palette of the first image among files dropped on the wheel. Async so decoding runs off the
/// UI thread. Returns a note for the wheel to show, if any.
#[tauri::command]
async fn image_palette_files(app: AppHandle, paths: Vec<String>) -> Result<Option<&'static str>, String> {
    show_image_palette(&app, palette::from_first_image(&paths)?)?;
    Ok((paths.len() > 1).then_some(FIRST_ONLY))
}

/// Palette of the clipboard: image data (a screenshot, "Copy image" in a browser) or, failing
/// that, the first image among files copied in File Explorer (a CF_HDROP file list).
#[tauri::command]
async fn image_palette_clipboard(app: AppHandle) -> Result<Option<&'static str>, String> {
    if let Ok(img) = app.clipboard().read_image() {
        show_image_palette(&app, palette::from_rgba(img.width(), img.height(), img.rgba().to_vec()))?;
        return Ok(None);
    }
    let files = arboard::Clipboard::new().and_then(|mut c| c.get().file_list()).map_err(|_| "No image")?;
    show_image_palette(&app, palette::from_first_image(&files).map_err(|_| "No image")?)?;
    Ok((files.len() > 1).then_some(FIRST_ONLY))
}

/// Shows the card beside the cursor. The wheel hides itself afterwards, after any note.
fn show_image_palette(app: &AppHandle, colors: Vec<[u8; 3]>) -> Result<(), String> {
    if colors.is_empty() {
        return Err("Empty image".into());
    }
    let p = app.cursor_position().map_err(|e| e.to_string())?;
    let at = windows::Win32::Foundation::POINT { x: p.x as i32, y: p.y as i32 };
    screen::show_card(app, at, &colors);
    Ok(())
}

/// Called by the card right after it starts a mouse drag; snaps it back on screen on release.
/// The wait for the button runs on a blocking thread, off the UI thread.
#[tauri::command]
async fn keep_on_screen(window: tauri::WebviewWindow) {
    let _ = tauri::async_runtime::spawn_blocking(move || screen::keep_on_screen(&window)).await;
}

#[tauri::command]
fn copy(app: AppHandle, text: String) {
    let _ = app.clipboard().write_text(text);
}

#[cfg(test)]
mod tests {
    /// Reads a file list from the real clipboard. Run after `Set-Clipboard -Path a.txt,b.jpg`:
    /// `cargo test clipboard_file_list -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn clipboard_file_list() {
        let files = arboard::Clipboard::new().unwrap().get().file_list().unwrap();
        println!("files: {files:?}");
        println!("palette: {:?}", crate::palette::from_first_image(&files));
    }
}

pub fn run() {
    let esc = screen::esc();
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if hotkey::is_current(shortcut) {
                        toggle_wheel(app);
                    } else if shortcut == &esc {
                        screen::cancel();
                    }
                })
                .build(),
        )
        .setup(move |app| {
            hotkey::init(app.handle());
            tray(app)?;
            for label in ["magnifier", "selection"] {
                if let Some(w) = app.get_webview_window(label) {
                    screen::exclude_from_capture(&w);
                    let _ = w.set_ignore_cursor_events(true);
                }
            }
            Ok(())
        })
        // Alt+F4 or any other close only hides a window; the app keeps running in the tray.
        .on_window_event(|w, e| {
            if let WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![start_picker, start_region, image_palette_files, image_palette_clipboard, keep_on_screen, copy, hotkey::get_hotkey, hotkey::set_hotkey, hotkey::reset_hotkey])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
