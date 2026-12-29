// A page of a service's site as the page script sees it, with a made-up service behind it: the
// `globals` of the script named last. Takes scripts as JSON strings, a line each, and answers each
// with what it gives, as Edge would: at once, with a promise left alone.
import { createInterface } from "node:readline";
import { pathToFileURL } from "node:url";
import { createContext, runInContext } from "node:vm";

const { globals } = await import(pathToFileURL(process.argv.at(-1)));
const world = createContext({ URLSearchParams, AbortController, AbortSignal, ...globals });

for await (const line of createInterface({ input: process.stdin })) {
  const given = runInContext(JSON.parse(line), world);
  console.log(JSON.stringify(given));
}
// A request under way would keep Node running.
process.exit();
