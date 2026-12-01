import { writeFileSync } from "node:fs";
import { setTimeout as sleep } from "node:timers/promises";

import { auditAccessibility } from "winui-svelte/accessibility/audit";

import type { Panel } from "#src/window/host/panel.svelte.ts";

// Development only: hot-window.ts loads it when EDGEPLUS_AUDIT_FILE names a file, which the window test sets;
// a bundled window never imports it. Once the window has laid out, it writes the audit's findings as JSON.

const POLL_MILLISECONDS = 250;
const LAYOUT_MILLISECONDS = 3000;
const MAXIMUM_POLLS = 400;

/** Waits for the open window to lay out, then writes the accessibility findings of its content to `file`. */
export async function auditWhenOpen({ panel, file }: { panel: Panel; file: string }) {
  for (let poll = 0; poll < MAXIMUM_POLLS; poll += 1) {
    const content = panel.window?.window.content;
    if (content !== undefined && content !== null) {
      await sleep(LAYOUT_MILLISECONDS);
      const findings = auditAccessibility(content);
      writeFileSync(file, JSON.stringify(findings, null, 2));
      return;
    }

    await sleep(POLL_MILLISECONDS);
  }
}
