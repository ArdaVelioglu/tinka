import { getCurrentWindow } from "@tauri-apps/api/window";

// One page serves every window; the window label decides which UI it gets.
const label = getCurrentWindow().label;
if (label === "magnifier") import("./magnifier");
else if (label === "card") import("./card");
else if (label === "settings") import("./settings");
else if (label === "selection") document.body.className = "selection";
else import("./wheel");
