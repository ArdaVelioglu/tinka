import { defineConfig } from "vite";

// Tauri runs Vite on a fixed port and watches src-tauri itself.
export default defineConfig({
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**"] },
  },
});
