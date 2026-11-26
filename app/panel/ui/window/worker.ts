import path from "node:path";
import { pathToFileURL } from "node:url";
import { MessagePort, workerData } from "node:worker_threads";

import { runOnUiThread } from "winui-svelte/thread";
import { z } from "zod";

import { createGuard } from "#src/zod-guard.ts";

// The UI thread (winui-svelte/thread): its apartment comes first, so
// everything loaded after it may create WinRT objects as it loads.

const windowPortsSchema = z.object({
  link: z.instanceof(MessagePort),
  modules: z.instanceof(MessagePort).optional()
});

/** What main.ts hands this thread: the link to the core and, run from source, the dev server's port. */
export type WindowPorts = z.infer<typeof windowPortsSchema>;

/** ui/dev/hot-window.ts, loaded by URL when run from source; zod checks only that its entry is a function. */
const isHotWindowModule = createGuard(
  z.looseObject({
    runHotWindow: z.function({
      input: [
        z.object({
          link: z.instanceof(MessagePort),
          modules: z.instanceof(MessagePort)
        })
      ],
      output: z.promise(z.void())
    })
  })
);

await runOnUiThread(async () => {
  const parsed = windowPortsSchema.safeParse(workerData);
  if (!parsed.success) {
    return;
  }

  const { link, modules } = parsed.data;
  const isBundled = modules === undefined;
  if (isBundled) {
    const { runSession } = await import("./host/run-session.ts");
    await runSession({ link });
    return;
  }

  const hotWindow = pathToFileURL(path.join(import.meta.dirname, "..", "dev", "hot-window.ts")).href;
  const hotWindowModule: unknown = await import(hotWindow);
  if (!isHotWindowModule(hotWindowModule)) {
    return;
  }

  await hotWindowModule.runHotWindow({
    link,
    modules
  });
});
