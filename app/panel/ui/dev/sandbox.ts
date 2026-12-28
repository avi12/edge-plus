import { execFileSync } from "node:child_process";
import path from "node:path";

// What keeps a core away from the Edge and the settings in use, for the dev
// server's sandbox and for the tests: a data folder of its own, and Edge as the
// installed folder read for its version only, so it never injects.

const EDGE_APP_PATHS_KEY = String.raw`HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\msedge.exe`;

function installedEdgeFolder() {
  const listing = execFileSync("reg", ["query", EDGE_APP_PATHS_KEY, "/ve"], { encoding: "utf8" });
  const match = /REG_SZ\s+(.+\.exe)\s*$/imu.exec(listing);
  if (match === null) {
    throw new Error("Edge is not installed: the sandboxed core reads its version from the install folder");
  }

  return path.dirname(match[1].trim());
}

/** The variables a sandboxed core is started with; `dataFolder` stands in for the user's own. */
export function sandboxEnvironment(dataFolder: string) {
  return {
    LOCALAPPDATA: dataFolder,
    EDGEPLUS_SIMULATE_EDGE_DIR: installedEdgeFolder()
  };
}
