import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Movement (CSS px) after which a press becomes a window drag instead of a click. */
const DRAG_PX = 4;

/**
 * Makes the current window draggable by pressing on `handle` and moving more than DRAG_PX.
 * Windows then moves the window; on release Rust snaps it back fully inside the work area.
 * Presses starting inside `skip` (a selector) never drag. Returns whether the last press dragged.
 */
export function draggable(handle: Element, skip?: string): () => boolean {
  let press: { x: number; y: number } | null = null;
  let dragged = false;

  handle.addEventListener("pointerdown", (e) => {
    const p = e as PointerEvent;
    if (p.button !== 0 || (skip && (p.target as Element).closest(skip))) return;
    press = { x: p.screenX, y: p.screenY };
    dragged = false;
  });

  window.addEventListener("pointermove", (e) => {
    if (!press || !(e.buttons & 1)) return;
    if (Math.hypot(e.screenX - press.x, e.screenY - press.y) <= DRAG_PX) return;
    press = null;
    dragged = true;
    getCurrentWindow().startDragging();
    invoke("keep_on_screen"); // waits for the release, then snaps the window back on screen
  });

  window.addEventListener("pointerup", () => (press = null));

  return () => dragged;
}
