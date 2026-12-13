import { defineConfig } from "vite";
import { winuiSvelte } from "winui-svelte/vite";

// What the window's dev server (ui/dev/window-modules.ts) reads: Svelte on
// WinUI. The window's modules are all under ui/, so the Rust core's folders
// stay unwatched: cargo's target/ alone put ~25,000 watch handles and ~290 MB
// into the window process.
const UNWATCHED_FOLDERS = ["src-tauri", "dist-app"].map(
  folder => `${import.meta.dirname.replaceAll("\\", "/")}/${folder}/**`
);

export default defineConfig({
  plugins: [winuiSvelte()],
  server: {
    watch: {
      ignored: UNWATCHED_FOLDERS
    }
  }
});
