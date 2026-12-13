import { cpSync, existsSync, mkdirSync, readFileSync, renameSync } from "node:fs";
import path from "node:path";

import { z } from "zod";

// Finishes dist/window, the window kit a published edgeplus.exe carries and
// unpacks: `winui build` (winui.config.ts) writes the bundles with dynwinrt,
// the C++ runtime it links, the Windows App SDK bootstrapper (bin/<arch>) and
// the theme resources beside them; this adds Node itself, names the bundles
// .mjs and adds the Windows App SDK runtime's packages, which the core
// installs for the user when they are missing.
//
//   bun run build:window

const ROOT = path.join(import.meta.dirname, "..");
const KIT = path.join(ROOT, "dist", "window");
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

function nugetCache() {
  const lock = winmdsLockSchema.safeParse(
    JSON.parse(readFileSync(path.join(ROOT, ".winapp", "winmds.lock.json"), "utf8"))
  );
  if (!lock.success) {
    throw new Error("Run bun run restore first: .winapp/winmds.lock.json names no NuGet cache");
  }

  return lock.data.nuget_cache_dir;
}

function copyRuntimePackage(name: string) {
  const from = path.join(
    nugetCache(),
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

  const to = path.join(KIT, "runtime", name);
  mkdirSync(path.dirname(to), { recursive: true });
  cpSync(from, to);
}

for (const name of BUNDLES) {
  renameSync(path.join(KIT, `${name}.js`), path.join(KIT, `${name}.mjs`));
}

// The tray's icon and its menu's pictures, which tray.mjs reads from beside it.
cpSync(path.join(ROOT, "ui", "tray", "edgeplus.ico"), path.join(KIT, "tray", "edgeplus.ico"));
cpSync(path.join(ROOT, "ui", "tray", "icons"), path.join(KIT, "tray", "icons"), { recursive: true });
cpSync(process.execPath, path.join(KIT, "node.exe"));
for (const name of RUNTIME_PACKAGES) {
  copyRuntimePackage(name);
}

process.stdout.write(`window kit: ${KIT}\n`);
