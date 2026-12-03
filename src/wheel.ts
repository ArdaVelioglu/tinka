import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { getCurrentWindow } from "@tauri-apps/api/window";
import logoUrl from "./assets/tinka-logo.svg";
import { draggable } from "./drag";

const C = 100; // center of the 200x200 viewBox
const R = 96; // outer radius
const r = 38; // inner radius (hole)
const PAD = 1.5; // degrees of gap on each side of a segment

const segments = [
  {
    id: "picker",
    label: "Picker",
    icon: '<circle cx="12" cy="12" r="6.5"/><path d="M12 2v5M12 17v5M2 12h5M17 12h5"/>',
  },
  {
    id: "region",
    label: "Region",
    icon: '<rect x="3" y="5" width="18" height="14" rx="1.5" stroke-dasharray="3 2.5"/>',
  },
  {
    id: "image",
    label: "Image",
    icon: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="9.5" r="1.6"/><path d="M3 17l5-5 4 4 3-3 6 6"/>',
  },
];

const pt = (rad: number, deg: number) => {
  const a = (deg * Math.PI) / 180;
  return [C + rad * Math.cos(a), C + rad * Math.sin(a)];
};
const xy = (rad: number, deg: number) => pt(rad, deg).map((n) => n.toFixed(2)).join(" ");

// Ring slice from angle a0 to a1 (degrees, clockwise, 0 = right). Spans < 180°, so large-arc is 0.
const sector = (a0: number, a1: number) =>
  `M${xy(R, a0)}A${R} ${R} 0 0 1 ${xy(R, a1)}L${xy(r, a1)}A${r} ${r} 0 0 0 ${xy(r, a0)}Z`;

const parts = segments.map((s, i) => {
  const mid = -90 + i * 120; // Picker at top, then clockwise
  const [ix, iy] = pt((R + r) / 2, mid);
  return `
    <g class="seg" role="button" tabindex="0" aria-label="${s.label}" data-id="${s.id}">
      <path class="bg" d="${sector(mid - 60 + PAD, mid + 60 - PAD)}"/>
      <svg class="icon" x="${ix - 11}" y="${iy - 18}" width="22" height="22" viewBox="0 0 24 24">${s.icon}</svg>
      <text x="${ix}" y="${iy + 16}">${s.label}</text>
    </g>`;
});

const wheel = document.querySelector<HTMLDivElement>(".wheel")!;
wheel.innerHTML = `
  <svg viewBox="0 0 200 200" width="200" height="200">
    <circle class="base" cx="${C}" cy="${C}" r="${R}"/>
    ${parts.join("")}
    <circle class="hub" cx="${C}" cy="${C}" r="${r - 5}"/>
    <image class="hub-logo" href="${logoUrl}" x="${C - 16.5}" y="${C - 16.5}" width="33" height="33"/>
    <text class="hub-text" x="${C}" y="${C + 3}"></text>
  </svg>`;

const hubText = wheel.querySelector<SVGTextElement>(".hub-text")!;
const logo = wheel.querySelector<SVGImageElement>(".hub-logo")!;

// Drag the wheel by its hub; a press on the hub without moving does nothing.
draggable(wheel.querySelector(".hub")!);
const imageSeg = wheel.querySelector<SVGGElement>('.seg[data-id="image"]')!;

/** Short message in the hub, wrapped to fit, e.g. "No image" when the clipboard holds none. */
function say(msg: unknown) {
  const lines: string[] = [];
  for (const word of String(msg).split(" ")) {
    const last = lines.length - 1;
    if (last >= 0 && (lines[last] + " " + word).length <= 12) lines[last] += " " + word;
    else lines.push(word);
  }
  hubText.replaceChildren(
    ...lines.map((line, i) => {
      const t = document.createElementNS("http://www.w3.org/2000/svg", "tspan");
      t.setAttribute("x", String(C));
      t.setAttribute("dy", i === 0 ? `${-(lines.length - 1) * 0.6}em` : "1.2em");
      t.textContent = line;
      return t;
    }),
  );
  logo.style.display = "none"; // the message takes the logo's place
}

/** After a card is shown: hide the wheel, first letting a note like "Using first image only" be read. */
function shown(note: string | null) {
  if (!note) return getCurrentWindow().hide();
  say(note);
  setTimeout(() => getCurrentWindow().hide(), 1500);
}

function pick(seg: Element) {
  const id = seg.getAttribute("data-id");
  if (id === "picker") return invoke("start_picker");
  if (id === "region") return invoke("start_region");
  invoke<string | null>("image_palette_clipboard").then(shown, say);
}

// Files dropped on the wheel: Tauri gives paths and the position in physical px.
getCurrentWebview().onDragDropEvent(({ payload }) => {
  const over =
    payload.type !== "leave" &&
    document
      .elementFromPoint(payload.position.x / devicePixelRatio, payload.position.y / devicePixelRatio)
      ?.closest(".seg") === imageSeg;
  imageSeg.classList.toggle("drop", over && payload.type !== "drop");
  if (payload.type === "drop" && over && payload.paths.length) {
    invoke<string | null>("image_palette_files", { paths: payload.paths }).then(shown, say);
  }
});

for (const seg of wheel.querySelectorAll(".seg")) {
  seg.addEventListener("click", () => pick(seg));
  seg.addEventListener("keydown", (e) => {
    const k = (e as KeyboardEvent).key;
    if (k === "Enter" || k === " ") pick(seg);
  });
}

// Reset the hub each time the wheel is reopened.
window.addEventListener("focus", () => {
  hubText.textContent = "";
  logo.style.display = "";
});

window.addEventListener("keydown", (e) => {
  if (e.key === "Escape") getCurrentWindow().hide();
});
