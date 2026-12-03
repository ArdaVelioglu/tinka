mod palette;
mod screen;

use screen::Mode;
use tauri::{AppHandle, Manager, PhysicalPosition};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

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
    let Some(w) = app.get_webview_window("main") else { return };
    if w.is_visible().unwrap_or(false) {
        let _ = w.hide();
        return;
    }
    if let (Ok(p), Ok(size)) = (app.cursor_position(), w.outer_size()) {
        let x = p.x as i32 - size.width as i32 / 2;
        let y = p.y as i32 - size.height as i32 / 2;
        let _ = w.set_position(PhysicalPosition::new(x, y));
    }
    let _ = w.show();
    let _ = w.set_focus();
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

#[tauri::command]
fn copy(app: AppHandle, text: String) {
    let _ = app.clipboard().write_text(text);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let hotkey = Shortcut::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyC);
    let esc = screen::esc();
    tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(move |app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if shortcut == &hotkey {
                        toggle_wheel(app);
                    } else if shortcut == &esc {
                        screen::cancel();
                    }
                })
                .build(),
        )
        .setup(move |app| {
            app.global_shortcut().register(hotkey)?;
            for label in ["magnifier", "selection"] {
                if let Some(w) = app.get_webview_window(label) {
                    screen::exclude_from_capture(&w);
                    let _ = w.set_ignore_cursor_events(true);
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![start_picker, start_region, copy])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
