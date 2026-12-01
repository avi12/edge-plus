import type { MessagePort } from "node:worker_threads";

import { runWindow } from "winui-svelte/window";

import type { Panel } from "./panel.svelte.ts";
import { startSession } from "./session.ts";

interface RunSessionOptions {
  link: MessagePort;
  onStart?: () => void;
  onPanel?: (panel: Panel) => void;
}

/**
 * Starts WinUI on this thread and the session once it is up; settles when the window closes. `onPanel` hears
 * the panel once it is made, which only the source run (ui/dev) uses.
 */
export function runSession({ link, onStart, onPanel }: RunSessionOptions) {
  return runWindow({
    onStart() {
      onStart?.();
      startSession({
        port: link,
        onPanel
      });
    }
  });
}
