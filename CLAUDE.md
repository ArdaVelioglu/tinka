# Tinka

Tinka is a free, open-source (MIT) color palette tool for **Windows only**. No accounts, no network access: everything runs locally.

## Name and brand (final)
- Product name **Tinka**. The repo, package and crate name is `tinka` (lib `tinka_lib`), and the app id is `dev.tinka.app`. The GitHub repo is already renamed to `tinka` (github.com/ArdaVelioglu/tinka, public) and `origin` points to it; the local folder is still `palet`.
- Colors: a neutral dark base with one accent. Every color is a CSS variable in `src/styles.css`: `--accent` #A9B8F5, `--accent-soft` rgba(169,184,245,0.28) for the hovered segment fill, and `--surface`, `--surface-raised`, `--text`, `--text-dim` plus a few border/contrast helpers.
- The accent is used **only** for the hovered or active wheel segment (soft fill, icon and label), the center logo, the copied swatch's outline on the card, and focus rings. Everything else is gray.
- Logo: a "small t" mark in `src/assets/tinka-logo.svg` (tight-cropped viewBox `10.5 5.5 31 36`, stroke #A9B8F5), shown at 33 px in the wheel's hub. Hub messages ("No image", ...) replace it while they show.
- App icon: a dark rounded-square tile (#18181B) with the mark centered; the full set comes from `tauri icon` with a 1024 px PNG rendered from the SVG. Tray icon: the same mark, simplified, readable at 16/32 px.

## Step 7 sub-steps (one at a time, commit after each, then stop for the user's test)
1. [x] Rename, colors and logo in the wheel center
2. [x] App icon set
3. [x] Tray icon with a menu: "Open wheel", "Quit". Closing the wheel must not quit the app.
4. [x] Remove leftover Tauri template files and text (welcome page, default icons, unused deps)
5. [x] LICENSE (MIT, copyright Arda Velioglu) done. README: the user provides a designed README and images (in `docs/images/`); do not write one.
6. [x] Windows installer via `tauri build` (NSIS, per-user, no admin rights); passed on a clean PC
7. [x] GitHub release notes draft: a draft pre-release v0.1.0 with the installer attached. Do not push tags or make the repo public.

## Stack
- Tauri v2, with a Rust backend in `src-tauri/`
- Vanilla TypeScript frontend built with Vite (`src/`, `index.html`). No UI framework.
- Run: `npm run tauri dev`. Build: `npm run tauri build`.

## Concept
A global hotkey opens a small, frameless, transparent, always-on-top **radial wheel** (pie menu) next to the mouse cursor. It has 3 segments:
1. **Picker**: click any pixel on screen and its HEX is copied.
2. **Region**: drag a rectangle on screen to see that area's dominant-color palette.
3. **Image**: drop an image file onto the segment (or use an image from the clipboard) to see its palette.

The hotkey defaults to **Ctrl+Alt+C** and toggles the wheel; Esc also hides it. It can be changed in Settings (tray menu) and is saved as `{"hotkey": "Ctrl+Alt+KeyC"}` in `config.json` in the app config dir (%APPDATA%\dev.tinka.app). Validation, saving and live re-registration live in `src-tauri/src/hotkey.rs`; a missing or invalid file means the default. The wheel is the `main` window, which starts hidden.

Results appear as a small card with color swatches and hex codes. Clicking a swatch copies its hex. The card stays open when focus moves elsewhere, and you can drag it from anywhere on it (as you can the wheel, by its center hub); both snap back inside the screen on release. It closes with Esc, its X button or the hotkey; while a card is open, the hotkey closes it instead of opening the wheel.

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
7. [x] Polish, icon, README, GitHub release (see "Step 7 sub-steps")

## Backlog
- [x] Result card stays open on focus loss (closes with Esc, X or the hotkey)
- [x] Result card is draggable
- [x] Multi-file drop on Image: use the first file that is an image (up to 32 are checked) and show "Using first image only"; "Not an image" if none is
- [x] Image segment reads image files copied in File Explorer (a CF_HDROP file list, via `arboard`) when the clipboard holds no bitmap; first image only, otherwise "No image"
- [x] Result card draggable from anywhere (more than 4 px; a press without moving still copies), snapped back inside the work area on release.
- [x] Wheel draggable by its center hub (more than 4 px; a press without moving does nothing), snapped back inside the work area on release. The hotkey still opens it at the cursor.
- [ ] Batch mode (one card per image)
- [x] Palette performance: downscale before clustering (long side about 400 px). Target under 1-2 s for a 24 MP image, with decoding off the UI thread. A 6000x4000 JPEG took about 7 s.
- [x] Palette quality:
  - merge perceptually close colors (delta E in Lab), so there are no near-duplicate swatches like #24C8DB and #24C7DB
  - each swatch is a real representative color of its cluster, not a mean of mixed hues
  - extra weight for saturated, distinct colors, so small but important colors survive
  - optionally drop a dominant flat background
  - Regression: on the 24 MP test image (blue-to-sand gradient, red, green and yellow blocks, an orange circle, a near-black square), red, green, yellow, orange and near-black must be separate swatches. The lion logo (black and vivid red on near-white) gave four whites, pink for the red and brown for the black. Also check a flat logo, a photo and a gradient.

## Next session
- The repo is public: https://github.com/ArdaVelioglu/tinka
- v0.1.0 is a pre-release (tag on 251329c). v0.2.0 (configurable shortcut) is the first normal release and marked Latest (tag on 7e40e1f): https://github.com/ArdaVelioglu/tinka/releases/tag/v0.2.0
- The README "Download for Windows" link under the hero points to https://github.com/ArdaVelioglu/tinka/releases/latest. Keep future releases normal (not pre-release) so that link keeps working.
- Optional, later: batch mode (one card per image); code signing via SignPath.
