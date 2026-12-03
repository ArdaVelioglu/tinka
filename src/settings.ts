import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

document.body.className = "settings";
document.body.innerHTML = `
  <main class="settings-box">
    <span class="field-label" id="hk-label">Open wheel shortcut</span>
    <button class="hotkey" aria-labelledby="hk-label" aria-describedby="hk-msg"></button>
    <p class="msg" id="hk-msg" role="status"></p>
    <button class="reset">Reset to default</button>
  </main>`;

const field = document.querySelector<HTMLButtonElement>(".hotkey")!;
const msgEl = document.querySelector<HTMLParagraphElement>(".msg")!;
const MODIFIERS = ["Control", "Alt", "Shift", "Meta"];
const IDLE_HINT = "Click to change. Esc cancels.";

let current = "";
let capturing = false;
let sawKey = false; // a non-modifier key was pressed in this capture

function say(text: string, error = false) {
  msgEl.textContent = text;
  msgEl.classList.toggle("error", error);
}

function show() {
  field.textContent = current || "No shortcut";
}

async function refresh() {
  const info = await invoke<{ label: string | null; problem: string | null }>("get_hotkey");
  current = info.label ?? "";
  if (!capturing) show();
  say(info.problem ?? IDLE_HINT, !!info.problem);
}

function startCapture() {
  capturing = true;
  sawKey = false;
  field.classList.add("capturing");
  field.textContent = "Press a shortcut...";
  say("Esc cancels.");
}

function stopCapture() {
  capturing = false;
  field.classList.remove("capturing");
  show();
}

// Rust validates and registers; on any failure the old shortcut keeps working.
async function apply(cmd: "set_hotkey" | "reset_hotkey", accel?: string) {
  try {
    current = await invoke<string>(cmd, accel ? { accel } : {});
    stopCapture();
    say(`Saved. Press ${current} to open the wheel.`);
  } catch (e) {
    await refresh(); // the shortcut may have changed even if saving the file failed
    if (capturing) field.textContent = "Press a shortcut...";
    say(String(e), true);
  }
}

field.addEventListener("click", () => (capturing ? stopCapture() : startCapture()));
document.querySelector(".reset")!.addEventListener("click", () => {
  stopCapture();
  apply("reset_hotkey");
});

window.addEventListener("keydown", (e) => {
  if (!capturing) return;
  e.preventDefault();
  const mods = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift", e.metaKey && "Win"].filter(
    Boolean,
  ) as string[];
  if (e.key === "Escape" && mods.length === 0) {
    stopCapture();
    say(IDLE_HINT);
    return;
  }
  if (MODIFIERS.includes(e.key)) {
    field.textContent = `${mods.join(" + ")} + ...`;
    return;
  }
  sawKey = true;
  apply("set_hotkey", [...mods, e.code].join("+"));
});

window.addEventListener("keyup", (e) => {
  if (!capturing || !MODIFIERS.includes(e.key) || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey) return;
  // All modifiers released without a normal key in between.
  if (!sawKey) say("Add a normal key, not just modifiers.", true);
  sawKey = false;
  field.textContent = "Press a shortcut...";
});

// Fresh state each time the window is opened from the tray; leaving it ends a capture.
getCurrentWindow().onFocusChanged(({ payload: focused }) => {
  if (focused) refresh();
  else if (capturing) stopCapture();
});

refresh();
