import assert from "node:assert/strict";
import { mkdtempSync, rmSync, statSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";

import { createSaveDetector } from "./save-detector.ts";

const FILE = "main.rs";
const MILLISECONDS_PER_HOUR = 3_600_000;

test("a file that was only read is not a saved one", context => {
  const folder = mkdtempSync(path.join(tmpdir(), "edgeplus-saves-"));
  context.after(() => rmSync(folder, { recursive: true }));
  const file = path.join(folder, FILE);
  writeFileSync(file, "");
  const hourLater = new Date(Date.now() + MILLISECONDS_PER_HOUR);
  const isSaved = createSaveDetector(folder);

  utimesSync(file, hourLater, statSync(file).mtime);
  assert.equal(isSaved(FILE), false, "read");
  utimesSync(file, hourLater, hourLater);
  assert.equal(isSaved(FILE), true, "written");
  assert.equal(isSaved(FILE), false, "read after that");
  rmSync(file);
  assert.equal(isSaved(FILE), true, "deleted");
});
