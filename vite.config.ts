import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // The content security policy only allows files, not the small ones that Vite writes inside the CSS.
  build: { assetsInlineLimit: 0 },
  // Otherwise it would erase the errors of Rust from the terminal.
  clearScreen: false,
  server: {
    // The same as `devUrl` in `tauri.conf.json`.
    port: 1420,
    strictPort: true,
    watch: { ignored: ["**/src-tauri/**", "**/crates/**", "**/target/**"] },
  },
});
