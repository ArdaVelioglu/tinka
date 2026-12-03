//! The "open wheel" global shortcut: validation, labels, the saved choice and live re-registration.
//! Accelerators are stored as "Ctrl+Alt+KeyC": modifiers, then a W3C `KeyboardEvent.code`.

use std::{path::PathBuf, str::FromStr, sync::Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

pub const DEFAULT: &str = "Ctrl+Alt+KeyC";
const IN_USE: &str = "That shortcut is already in use. Try another.";

/// The registered shortcut; `None` only if even the default could not be registered.
static CURRENT: Mutex<Option<Shortcut>> = Mutex::new(None);
/// Why the saved shortcut isn't active, shown in the settings window until the next change.
static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

pub fn is_current(s: &Shortcut) -> bool {
    CURRENT.lock().unwrap().as_ref() == Some(s)
}

fn default() -> Shortcut {
    parse(DEFAULT).expect("default shortcut is valid")
}

/// Parses and validates an accelerator. The error is a short message for the settings window.
pub fn parse(accel: &str) -> Result<Shortcut, &'static str> {
    let mut parts: Vec<&str> = accel.split('+').map(str::trim).collect();
    let key = parts.pop().filter(|k| !k.is_empty()).ok_or("Press a shortcut.")?;
    let mut mods = Modifiers::empty();
    for m in parts {
        mods |= match m {
            "Ctrl" => Modifiers::CONTROL,
            "Alt" => Modifiers::ALT,
            "Shift" => Modifiers::SHIFT,
            "Win" => Modifiers::META,
            _ => return Err("That modifier isn't supported."),
        };
    }
    let code = Code::from_str(key).map_err(|_| "That key isn't supported.")?;
    check(mods, code)?;
    Ok(Shortcut::new(Some(mods), code))
}

fn check(mods: Modifiers, code: Code) -> Result<(), &'static str> {
    use Code::*;
    let (ctrl, alt, shift) = (Modifiers::CONTROL, Modifiers::ALT, Modifiers::SHIFT);
    if mods.intersects(Modifiers::META | Modifiers::SUPER) || matches!(code, MetaLeft | MetaRight) {
        return Err("The Windows key can't be used.");
    }
    if matches!(code, ControlLeft | ControlRight | AltLeft | AltRight | ShiftLeft | ShiftRight) {
        return Err("Add a normal key, not just modifiers.");
    }
    if !mods.intersects(ctrl | alt | shift) {
        return Err("Add Ctrl, Alt or Shift.");
    }
    if code == Escape {
        return Err("Esc can't be used.");
    }
    if code == Delete && mods.contains(ctrl | alt) {
        return Err("Ctrl + Alt + Delete is reserved by Windows.");
    }
    if code == F4 && mods.contains(alt) {
        return Err("Alt + F4 closes windows.");
    }
    if mods == ctrl && matches!(code, KeyC | KeyV | KeyX | KeyZ) {
        return Err("Ctrl + C, V, X and Z are copy, paste, cut and undo.");
    }
    if mods == shift && types_text(code) {
        return Err("Shift with that key would block typing it.");
    }
    Ok(())
}

/// Keys that type a character or edit text, which Shift alone must not take over.
fn types_text(code: Code) -> bool {
    let name = code.to_string();
    ["Key", "Digit", "Numpad"].iter().any(|p| name.starts_with(p))
        || [
            "Space", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash", "Semicolon", "Quote",
            "Backquote", "Comma", "Period", "Slash", "IntlBackslash", "Enter", "Tab", "Backspace",
        ]
        .contains(&name.as_str())
}

fn mod_names(s: &Shortcut) -> Vec<&'static str> {
    [(Modifiers::CONTROL, "Ctrl"), (Modifiers::ALT, "Alt"), (Modifiers::SHIFT, "Shift")]
        .into_iter()
        .filter(|(m, _)| s.mods.contains(*m))
        .map(|(_, n)| n)
        .collect()
}

/// "Ctrl+Alt+KeyC", the stored form.
fn accel(s: &Shortcut) -> String {
    let mut parts: Vec<String> = mod_names(s).into_iter().map(String::from).collect();
    parts.push(s.key.to_string());
    parts.join("+")
}

/// "Ctrl + Alt + C", for people.
pub fn label(s: &Shortcut) -> String {
    let name = s.key.to_string();
    let key = ["Key", "Digit", "Arrow"].iter().find_map(|p| name.strip_prefix(p)).unwrap_or(&name);
    let mut parts = mod_names(s);
    parts.push(key);
    parts.join(" + ")
}

pub fn tooltip() -> String {
    match *CURRENT.lock().unwrap() {
        Some(s) => format!("Tinka ({})", label(&s)),
        None => "Tinka (no shortcut, see Settings)".into(),
    }
}

#[derive(Serialize, Deserialize)]
struct Config {
    hotkey: String,
}

fn config_file(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|d| d.join("config.json"))
}

fn load(app: &AppHandle) -> Option<String> {
    let text = std::fs::read_to_string(config_file(app)?).ok()?;
    serde_json::from_str::<Config>(&text).ok().map(|c| c.hotkey)
}

fn save(app: &AppHandle, s: &Shortcut) -> Result<(), String> {
    let file = config_file(app).ok_or("no config folder")?;
    std::fs::create_dir_all(file.parent().unwrap()).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&Config { hotkey: accel(s) }).map_err(|e| e.to_string())?;
    std::fs::write(file, json).map_err(|e| e.to_string())
}

/// Registers the saved shortcut at startup. A missing or invalid file means the default; if the
/// saved one can't be registered, the default is used and the settings window explains why.
pub fn init(app: &AppHandle) {
    let wanted = load(app).and_then(|a| parse(&a).ok()).unwrap_or_else(default);
    let gs = app.global_shortcut();
    if gs.register(wanted).is_ok() {
        *CURRENT.lock().unwrap() = Some(wanted);
        return;
    }
    let def = default();
    let fallback = wanted != def && gs.register(def).is_ok();
    *CURRENT.lock().unwrap() = fallback.then_some(def);
    *PROBLEM.lock().unwrap() = Some(if fallback {
        format!("{} is in use by another app, so Tinka is using {} for now.", label(&wanted), label(&def))
    } else {
        format!("{} is in use by another app. Pick another shortcut.", label(&wanted))
    });
}

/// Registers the new shortcut before releasing the old one, so a failure leaves the old one working.
/// Sync command: Tauri runs it on the main thread, which owns the hotkey window (RegisterHotKey).
#[tauri::command]
pub fn set_hotkey(app: AppHandle, accel: String) -> Result<String, String> {
    let new = parse(&accel)?;
    let gs = app.global_shortcut();
    let old = *CURRENT.lock().unwrap();
    if old != Some(new) {
        gs.register(new).map_err(|_| IN_USE)?;
        if let Some(old) = old {
            let _ = gs.unregister(old);
        }
        *CURRENT.lock().unwrap() = Some(new);
    }
    *PROBLEM.lock().unwrap() = None;
    if let Some(tray) = app.tray_by_id("tinka") {
        let _ = tray.set_tooltip(Some(tooltip()));
    }
    save(&app, &new).map_err(|e| format!("Changed, but it couldn't be saved for next start ({e})."))?;
    Ok(label(&new))
}

#[tauri::command]
pub fn reset_hotkey(app: AppHandle) -> Result<String, String> {
    set_hotkey(app, DEFAULT.into())
}

#[derive(Serialize)]
pub struct HotkeyInfo {
    label: Option<String>,
    problem: Option<String>,
}

#[tauri::command]
pub fn get_hotkey() -> HotkeyInfo {
    HotkeyInfo { label: CURRENT.lock().unwrap().map(|s| label(&s)), problem: PROBLEM.lock().unwrap().clone() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_round_trips() {
        let s = parse(DEFAULT).unwrap();
        assert_eq!(accel(&s), DEFAULT);
        assert_eq!(label(&s), "Ctrl + Alt + C");
        assert_eq!(label(&parse("Shift+Alt+Digit5").unwrap()), "Alt + Shift + 5");
        assert_eq!(label(&parse("Ctrl+ArrowUp").unwrap()), "Ctrl + Up");
    }

    #[test]
    fn rejects_unusable_combos() {
        for bad in [
            "KeyC",              // no modifier
            "Ctrl+ControlLeft",  // modifiers only
            "Win+KeyC",          // Windows key
            "Ctrl+Alt+Delete",
            "Alt+F4",
            "Ctrl+Shift+Alt+F4",
            "Ctrl+KeyC",
            "Ctrl+KeyV",
            "Ctrl+KeyX",
            "Ctrl+KeyZ",
            "Shift+KeyA",        // would block typing "A"
            "Ctrl+Escape",
            "Ctrl+NotAKey",
            "Hyper+KeyC",
            "",
        ] {
            assert!(parse(bad).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn accepts_reasonable_combos() {
        for good in ["Ctrl+Alt+KeyC", "Ctrl+Shift+KeyC", "Ctrl+Shift+KeyZ", "Alt+Shift+KeyP", "Shift+F9", "Ctrl+F12"] {
            assert!(parse(good).is_ok(), "{good} should be accepted");
        }
    }
}
