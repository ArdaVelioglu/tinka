import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

document.body.className = "card";
document.body.innerHTML = `
  <div class="card-box">
    <div class="card-title">Palette <span>click to copy</span></div>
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

rows.addEventListener("click", async (e) => {
  const row = (e.target as Element).closest<HTMLButtonElement>(".row");
  if (!row) return;
  const hex = row.dataset.hex!;
  await invoke("copy", { text: hex });
  const code = row.querySelector(".code")!;
  code.textContent = "Copied";
  setTimeout(() => (code.textContent = hex), 900);
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") hide();
});
window.addEventListener("blur", hide);
