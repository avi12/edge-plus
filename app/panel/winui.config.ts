import path from "node:path";

import { defineConfig } from "winui-svelte/config";

const PROJECT_ROOT = import.meta.dirname;

export default defineConfig({
  manifest: {
    name: "Edge+",
    description: "Edge+ - the panel: a Tauri core in Rust and a WinUI 3 window drawn from TypeScript"
  },
  build: {
    entries: {
      main: path.join(PROJECT_ROOT, "ui", "main.ts"),
      tray: path.join(PROJECT_ROOT, "ui", "tray", "tray.ts"),
      "window/worker": path.join(PROJECT_ROOT, "ui", "window", "worker.ts")
    },
    outDirectory: path.join("dist", "window"),
    isMinified: true
  }
});
