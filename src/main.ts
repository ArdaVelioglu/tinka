import { getCurrentWindow } from "@tauri-apps/api/window";

// One page serves every window; the window label decides which UI it gets.
if (getCurrentWindow().label === "magnifier") import("./magnifier");
else import("./wheel");
