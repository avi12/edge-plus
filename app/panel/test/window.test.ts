import { strict as assert } from "node:assert";
import { existsSync, mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { after, before, describe, it } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";

import { ownProcessTree } from "./process-tree.ts";
import { type RealCore, startRealCore } from "./real-core.ts";
import { act, exists, names, pixel, read, toggles } from "./uia.ts";

// The panel window against the real core, on a desktop of its own
// (scripts/desktop/on-desktop.ps1) and in a sandbox (real-core.ts): it opens,
// shows every switch, and a flipped switch is saved by the core and shown
// again from what the core says. The window is driven only through UI
// Automation patterns and read back from what Windows drew. Run `cargo build`
// first.

const POLL_MILLISECONDS = 400;
const WAIT_MILLISECONDS = 30_000;
const LIGHT_LUMINANCE_GAP = 60;
const RED_END = 2;
const GREEN_END = 4;
const BLUE_END = 6;
const HEX = 16;
const BLUE_LEAD = 40;
const SWITCH_TRACK_ACROSS = "0.2";
const SWITCH_KEYS = [
  "nativeSplit",
  "livePreview",
  "theming",
  "cyberpunkSkin",
  "webUiFollowsTheme",
  "readingTheme",
  "remixTheme",
  "enhancedFind",
  "googleVoices",
  "claudeVoices",
  "chatgptVoices",
  "audioOutput",
  "voicesByLanguage",
  "protocolHandlers",
  "remoteDebugging",
  "quietDevMode",
  "startWithWindows",
  "autoInject",
  "autoUpdate"
];

// What a fresh install has the other way round.
const FLIPS = [
  {
    control: "switch",
    key: "nativeSplit",
    isOn: false
  },
  {
    control: "chip",
    key: "claudeVoices",
    isOn: true
  }
];

// The skin is part of theming, which is off in a fresh install.
const HELD_KEY = "cyberpunkSkin";
// Shown whatever is switched on, and filled in the theme's own colour.
const THEMED_CONTROL = "store-link";

function until(description: string) {
  return async (check: () => boolean) => {
    const deadline = Date.now() + WAIT_MILLISECONDS;
    while (Date.now() < deadline) {
      if (check()) {
        return;
      }

      await sleep(POLL_MILLISECONDS);
    }

    throw new Error(`timed out waiting for ${description}`);
  };
}

function luminance(color: string) {
  const red = Number.parseInt(color.slice(0, RED_END), HEX);
  const green = Number.parseInt(color.slice(RED_END, GREEN_END), HEX);
  const blue = Number.parseInt(color.slice(GREEN_END, BLUE_END), HEX);
  return (red + green + blue) / (BLUE_END / 2);
}

function accentLead(color: string) {
  const red = Number.parseInt(color.slice(0, RED_END), HEX);
  const blue = Number.parseInt(color.slice(GREEN_END, BLUE_END), HEX);
  return blue - red;
}

describe("the panel window", () => {
  let core: RealCore | undefined;
  let pid = 0;
  let processTree: number[] = [];

  before(async () => {
    core = await startRealCore();
    pid = core.windowPid;
    processTree = ownProcessTree(pid);
  });

  after(() => {
    core?.stop();
    for (const processId of processTree) {
      assert.throws(() => process.kill(processId, 0), `process ${processId} is still alive`);
    }
  });

  it("renders every switch of the View", () => {
    const shown = toggles(pid);
    for (const key of SWITCH_KEYS) {
      const found = shown.find(entry => entry.id === `switch-${key}`);
      assert.ok(found, `a switch for ${key}`);
      assert.equal(found.enabled, key !== HELD_KEY, `the switch for ${key} is held only without theming`);
    }

    assert.equal(shown.length, SWITCH_KEYS.length);
    assert.ok(names(pid).includes("Split into any grid"));
  });

  it("draws the accent on a switch that is on", () => {
    const color = pixel({
      pid,
      id: "switch-nativeSplit",
      across: SWITCH_TRACK_ACROSS
    });
    assert.ok(accentLead(color) > BLUE_LEAD, `the switch is accent blue, not ${color}`);
  });

  for (const { control, key, isOn } of FLIPS) {
    it(`saves a flipped ${control} in the core and shows the state the core answers with`, async () => {
      const id = `switch-${key}`;
      const before = read({
        pid,
        id
      }).toggle;
      act({
        pid,
        id,
        action: "toggle"
      });
      await until(`the ${control} to change`)(
        () =>
          read({
            pid,
            id
          }).toggle !== before
      );
      await until("the core to save it")(
        () =>
          core?.settings().includes(`"${key}":${isOn}`) === true ||
          core?.settings().includes(`"${key}": ${isOn}`) === true
      );
    });
  }
});

describe("the panel window in each theme", () => {
  async function luminanceIn(theme: string) {
    const core = await startRealCore({ theme });
    try {
      await until("the theming card")(() =>
        exists({
          pid: core.windowPid,
          id: THEMED_CONTROL
        })
      );
      await sleep(POLL_MILLISECONDS);
      return luminance(
        pixel({
          pid: core.windowPid,
          id: THEMED_CONTROL
        })
      );
    } finally {
      core.stop();
    }
  }

  it("draws its controls light in the light theme and dark in the dark one", async () => {
    const light = await luminanceIn("light");
    const dark = await luminanceIn("dark");
    assert.ok(light - dark > LIGHT_LUMINANCE_GAP, `light ${light} against dark ${dark}`);
  });
});

describe("the panel window's accessibility", () => {
  it("passes winui-svelte's audit with no finding", async () => {
    const folder = mkdtempSync(path.join(tmpdir(), "edgeplus-audit-"));
    const auditFile = path.join(folder, "findings.json");
    const core = await startRealCore({ auditFile });
    try {
      await until("the audit report")(() => existsSync(auditFile));
      await sleep(POLL_MILLISECONDS);
      const findings: unknown = JSON.parse(readFileSync(auditFile, "utf8"));
      assert.deepEqual(findings, []);
    } finally {
      core.stop();
      rmSync(folder, {
        recursive: true,
        force: true
      });
    }
  });
});
