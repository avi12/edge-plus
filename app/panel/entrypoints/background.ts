import { defineBackground } from "winui-svelte/entrypoints";

import { startDevServer } from "#src/dev/dev-server.ts";

export default defineBackground({
  main: startDevServer
});
