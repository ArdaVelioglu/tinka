# palet

Free, open-source (MIT) color palette tool for **Windows only**. No accounts, no network access: everything runs locally.

## Stack
- Tauri v2, with a Rust backend in `src-tauri/`
- Vanilla TypeScript frontend built with Vite (`src/`, `index.html`). No UI framework.
- Run: `npm run tauri dev`. Build: `npm run tauri build`.

## Concept
A global hotkey opens a small, frameless, transparent, always-on-top **radial wheel** (pie menu) next to the mouse cursor. It has 3 segments:
1. **Picker**: click any pixel on screen and its HEX is copied.
2. **Region**: drag a rectangle on screen to see that area's dominant-color palette.
3. **Image**: drop an image file onto the segment (or use an image from the clipboard) to see its palette.

The hotkey is **Ctrl+Alt+C**, which toggles the wheel; Esc also hides it. It is registered in `src-tauri/src/lib.rs`. The wheel is the `main` window, which starts hidden.

Results appear as a small card with color swatches and hex codes. Clicking a swatch copies its hex. The card stays open when focus moves elsewhere, and you drag it by its title bar. It closes with Esc, its X button or the hotkey; while a card is open, the hotkey closes it instead of opening the wheel.

## Screen reading (decided in step 4)
- GDI `BitBlt` from the screen DC, using physical virtual-desktop coordinates. tao makes the process per-monitor-v2 DPI aware, so `GetCursorPos`, hook points and GDI reads all agree across scaling levels and monitors without conversion.
- During a screen session, a `WH_MOUSE_LL` hook swallows the clicks so the app underneath never sees them. Esc is registered as a global shortcut only for the duration of the session.
- One web page serves every window; `src/main.ts` dispatches on the window label.

## Rules
- Build one step at a time. The user tests each step on their Windows PC before the next one starts.
- Make no network calls and add no telemetry. Prefer official Tauri plugins and keep dependencies minimal.

## Steps
1. [x] Scaffold + runs
2. [x] Hotkey opens a transparent wheel window at the cursor
3. [x] Wheel UI with 3 hoverable segments
4. [x] Picker mode
5. [x] Region mode + palette algorithm
6. [ ] Image drop + clipboard
7. [ ] Polish, icon, README, GitHub release

## Backlog
- [x] Result card stays open on focus loss (closes with Esc, X or the hotkey)
- [x] Result card is draggable
- [ ] Palette quality: TODO, the user will add the details
