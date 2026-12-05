<p align="center">
  <img src="docs/images/banner.png" alt="Tinka" width="100%">
</p>

<p align="center">
  <b>Tinka</b> is a free, open-source color palette tool for Windows.<br>
  Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd>, pick what you need, and the colors are on your clipboard.
</p>

<p align="center">
  <img src="docs/images/hero.gif" alt="Tinka demo: opening the wheel, picking a pixel, dragging over a region and copying a color from the palette card" width="860">
</p>

<p align="center"><a href="https://github.com/ArdaVelioglu/tinka/releases/latest"><b>Download for Windows</b></a> · <a href="#install">Install notes</a></p>

## What it does

A small radial wheel opens at your cursor with three tools. Pick one, and it goes away when you are done.

<p align="center">
  <img src="docs/images/wheel.png" alt="The Tinka wheel" width="260">
</p>

### Picker

Click any pixel on your screen. A magnifier follows the cursor, and the HEX code is copied when you click.

<p align="center">
  <img src="docs/images/picker.png" alt="The Picker magnifier over a golden stripe, showing #C7A46E" width="560">
</p>

### Region

Drag a rectangle over anything on screen. Tinka reads the pixels inside it and shows the dominant colors as a palette card, up to eight swatches. Click a swatch to copy its HEX code.

<p align="center">
  <img src="docs/images/region.png" alt="Dragging a selection rectangle over a photo" width="560">
</p>
<p align="center">
  <img src="docs/images/card.png" alt="The resulting palette card next to the photo" width="760">
</p>

### Image

Give Tinka an image and get a palette back. Any of these work:

- drop one or more image files onto the wheel's Image segment (the first image is used)
- copy an image to the clipboard, then open the wheel and choose Image
- copy an image file in Explorer with <kbd>Ctrl</kbd> + <kbd>C</kbd>, then choose Image

### The palette card

- Click a color to copy its HEX code.
- Drag the card anywhere. It stays open while you switch windows, until you close it with <kbd>Esc</kbd> (while the card is focused), the X button, or the hotkey.
- Colors are picked from real pixels, with near-duplicates merged and the dominant background placed last, so palettes look like the image and not like a muddy average.

## Install

1. Download the latest installer from [Releases](https://github.com/ArdaVelioglu/tinka/releases).
2. Run it. Tinka installs for your user and does not need administrator rights.
3. Tinka starts in the system tray. Press <kbd>Ctrl</kbd> + <kbd>Alt</kbd> + <kbd>C</kbd> (default, can be changed in Settings from the tray menu) to open the wheel. Right-click the tray icon for **Open wheel**, **Settings** and **Quit**.

> **Windows SmartScreen:** Tinka is a new, unsigned app, so Windows may show "Windows protected your PC". Click **More info**, then **Run anyway**. The full source is in this repository if you want to check it first.

Requires Windows 10 (version 2004 or later) or Windows 11.

## Build from source

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org), and the Visual Studio Build Tools with the "Desktop development with C++" workload.

```powershell
git clone https://github.com/ArdaVelioglu/tinka.git
cd tinka
npm install
npm run tauri dev      # run in development
npm run tauri build    # build the installer
```

Tinka is built with [Tauri](https://tauri.app) v2 (Rust and TypeScript).

## Privacy

Tinka works entirely on your computer. It has no account, no analytics, and your screen contents are never uploaded.

## License

[MIT](LICENSE) © Arda Velioglu

Photo in the screenshots by mahmoud azmy on [Unsplash](https://unsplash.com).
