import { cpSync, existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import path from "node:path";

import { defineConfig } from "winui-svelte/config";
import { z } from "zod";

const PROJECT_ROOT = import.meta.dirname;
const BUNDLES = ["main", "tray", path.join("window", "worker")];
const ARCHITECTURE = "x64";
const RUNTIME_VERSION = "2.2.0";
const RUNTIME_PACKAGES = [
  "Microsoft.WindowsAppRuntime.2.msix",
  "Microsoft.WindowsAppRuntime.DDLM.2.msix",
  "Microsoft.WindowsAppRuntime.Main.2.msix",
  "Microsoft.WindowsAppRuntime.Singleton.2.msix"
];

const winmdsLockSchema = z.object({ nuget_cache_dir: z.string() });

function nugetCache(root: string) {
  const lock = winmdsLockSchema.safeParse(
    JSON.parse(readFileSync(path.join(root, ".winapp", "winmds.lock.json"), "utf8"))
  );
  if (!lock.success) {
    throw new Error("Run bun run restore first: .winapp/winmds.lock.json names no NuGet cache");
  }

  return lock.data.nuget_cache_dir;
}

function copyRuntimePackage({ root, outDirectory, name }: { root: string; outDirectory: string; name: string }) {
  const from = path.join(
    nugetCache(root),
    "microsoft.windowsappsdk.runtime",
    RUNTIME_VERSION,
    "tools",
    "MSIX",
    `win10-${ARCHITECTURE}`,
    name
  );
  if (!existsSync(from)) {
    throw new Error(`The window kit needs ${from}`);
  }

  const to = path.join(outDirectory, "runtime", name);
  mkdirSync(path.dirname(to), { recursive: true });
  cpSync(from, to);
}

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
  },
  // Finishes the window kit a published edgeplus.exe carries and unpacks:
  // names the bundles .mjs, adds the tray's icons, Node itself and the Windows
  // App SDK runtime's packages, which the core installs when they are missing.
  hooks: {
    "build:done"({ root, outDirectory }) {
      for (const name of BUNDLES) {
        renameSync(path.join(outDirectory, `${name}.js`), path.join(outDirectory, `${name}.mjs`));
      }

      cpSync(path.join(root, "ui", "tray", "edgeplus.ico"), path.join(outDirectory, "tray", "edgeplus.ico"));
      cpSync(path.join(root, "ui", "tray", "icons"), path.join(outDirectory, "tray", "icons"), { recursive: true });
      cpSync(process.execPath, path.join(outDirectory, "node.exe"));
      for (const name of RUNTIME_PACKAGES) {
        copyRuntimePackage({
          root,
          outDirectory,
          name
        });
      }
    }
  }
});
