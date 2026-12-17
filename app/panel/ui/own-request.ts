import path from "node:path";

// What the window's process (main.ts) and the tray's (tray/tray.ts) share:
// how each tells whether it runs from the checkout's sources, and the frame
// each sends the core on its own, outside any request of the core's.

const SOURCE_EXTENSION = ".ts";
const OWN_REQUEST_IDENTIFIER = 0;

/** Whether the module at `file` (its `import.meta.filename`) runs from source rather than from the window kit. */
export function isFromSource(file: string) {
  return path.extname(file) === SOURCE_EXTENSION;
}

/** A frame of `type` this process sends of its own accord: id 0, which no request of the core's uses. */
export function ownRequest(type: string) {
  return {
    id: OWN_REQUEST_IDENTIFIER,
    type,
    timestamp: Date.now()
  };
}
