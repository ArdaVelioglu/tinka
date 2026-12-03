import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { draggable } from "./drag";

document.body.className = "card";
document.body.innerHTML = `
  <div class="card-box">
    <div class="card-title">
      Palette <span>click to copy</span>
      <button class="close" aria-label="Close">
        <svg viewBox="0 0 12 12" width="10" height="10"><path d="M2 2l8 8M10 2l-8 8"/></svg>
      </button>
    </div>
    <ul class="rows"></ul>
  </div>`;

const rows = document.querySelector<HTMLUListElement>(".rows")!;
const hide = () => getCurrentWindow().hide();

// Hexes come from Rust's "#RRGGBB" formatter, so they are safe to put into markup.
listen<string[]>("palette", ({ payload }) => {
  rows.innerHTML = payload
    .map(
      (hex) => `<li><button class="row" data-hex="${hex}" aria-label="Copy ${hex}">
        <span class="chip" style="background:${hex}"></span><span class="code">${hex}</span>
      </button></li>`,
    )
    .join("");
  rows.querySelector("button")?.focus();
});

// Drag from anywhere on the card; a press that doesn't move stays a click. The X only ever clicks.
const dragged = draggable(document.querySelector(".card-box")!, ".close");

rows.addEventListener("click", async (e) => {
  const row = (e.target as Element).closest<HTMLButtonElement>(".row");
  // A mouse click that ended a drag doesn't copy; keyboard clicks (detail 0) always do.
  if (!row || (dragged() && e.detail !== 0)) return;
  const hex = row.dataset.hex!;
  await invoke("copy", { text: hex });
  const code = row.querySelector(".code")!;
  code.textContent = "Copied";
  row.classList.add("copied");
  setTimeout(() => {
    code.textContent = hex;
    row.classList.remove("copied");
  }, 900);
});

document.querySelector(".close")!.addEventListener("click", hide);

// The card stays open when focus moves elsewhere; Esc, the X button or the hotkey close it.
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") hide();
});
