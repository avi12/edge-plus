import { statSync } from "node:fs";
import path from "node:path";

/**
 * Whether what happened to a file under `folder` changed it. Windows also tells of a file that was
 * only read, for the time of the last read is written down.
 */
export function createSaveDetector(folder: string) {
  const startedAt = Date.now();
  const savedAt = new Map<string, number>();
  return (file: string) => {
    const written = statSync(path.join(folder, file), { throwIfNoEntry: false })?.mtimeMs;
    const isOnlyRead = written !== undefined && written <= (savedAt.get(file) ?? startedAt);
    if (isOnlyRead) {
      return false;
    }

    savedAt.set(file, written ?? 0);

    return true;
  };
}
