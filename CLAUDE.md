# palet

Free, open-source (MIT) color palette tool for **Windows only**. No accounts, no network access: everything runs locally.

## Next session
1. Test the card drag and the wheel drag (Backlog), and tick them once confirmed.
2. Decide the final project name. "palet" is a placeholder: it is used in package.json, Cargo.toml, tauri.conf.json (productName, identifier `dev.palet.app`), window titles, the hub label and the GitHub repo name.
3. Step 7: app icon; tray icon with a Quit menu (today the app can only be stopped from the terminal); clean up template leftovers (macOS/mobile icons, README, `.vscode`); Windows installer (`npm run tauri build`, NSIS/MSI); README with screenshots and the hotkey; MIT LICENSE file; GitHub release.
4. Backlog items still open (see below).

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
6. [x] Image drop + clipboard
7. [ ] Polish, icon, README, GitHub release

## Backlog
- [x] Result card stays open on focus loss (closes with Esc, X or the hotkey)
- [x] Result card is draggable
- [x] Multi-file drop on Image: use the first file that is an image (up to 32 are checked) and show "Using first image only"; "Not an image" if none is
- [x] Image segment reads image files copied in File Explorer (a CF_HDROP file list, via `arboard`) when the clipboard holds no bitmap; first image only, otherwise "No image"
- [ ] Result card draggable from anywhere (more than 4 px; a press without moving still copies), snapped back inside the work area on release. Awaiting the user's test.
- [ ] Wheel draggable by its center hub (more than 4 px; a press without moving does nothing), snapped back inside the work area on release. The hotkey still opens it at the cursor. Awaiting the user's test.
- [ ] Batch mode (one card per image)
- [x] Palette performance: downscale before clustering (long side about 400 px). Target under 1–2 s for a 24 MP image, with decoding off the UI thread. A 6000×4000 JPEG took about 7 s.
- [x] Palette quality:
  - merge perceptually close colors (delta E in Lab), so there are no near-duplicate swatches like #24C8DB and #24C7DB
  - each swatch is a real representative color of its cluster, not a mean of mixed hues
  - extra weight for saturated, distinct colors, so small but important colors survive
  - optionally drop a dominant flat background
  - Regression: on the 24 MP test image (blue-to-sand gradient, red, green and yellow blocks, an orange circle, a near-black square), red, green, yellow, orange and near-black must be separate swatches. The lion logo (black and vivid red on near-white) gave four whites, pink for the red and brown for the black. Also check a flat logo, a photo and a gradient.
