import { listen } from "@tauri-apps/api/event";

const N = 11; // must match N in src-tauri/src/picker.rs

document.body.className = "magnifier";
document.body.innerHTML = `
  <div class="lens"><canvas width="${N}" height="${N}"></canvas><div class="cell"></div></div>
  <div class="pill" role="status"><span class="swatch"></span><span class="hex"></span></div>`;

const ctx = document.querySelector("canvas")!.getContext("2d")!;
const img = ctx.createImageData(N, N);
const swatch = document.querySelector<HTMLSpanElement>(".swatch")!;
const hexEl = document.querySelector<HTMLSpanElement>(".hex")!;

listen<{ hex: string; px: number[] }>("magnify", ({ payload }) => {
  document.body.classList.remove("toast");
  for (let i = 0; i < N * N; i++) {
    img.data.set([payload.px[i * 3], payload.px[i * 3 + 1], payload.px[i * 3 + 2], 255], i * 4);
  }
  ctx.putImageData(img, 0, 0);
  swatch.style.background = payload.hex;
  hexEl.textContent = payload.hex;
});

listen<string>("picked", ({ payload }) => {
  document.body.classList.add("toast");
  swatch.style.background = payload;
  hexEl.textContent = `Copied ${payload}`;
});
