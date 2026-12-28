// A page of gemini.google.com as the page script sees it, with a made-up service behind it. Takes
// scripts as JSON strings, a line each, and answers each with what it gives, as Edge would: at once,
// with a promise left alone. The tokens are made up; the test looks for them in every answer.
import { createInterface } from "node:readline";
import { createContext, runInContext } from "node:vm";

const token = "secret-token-1";
const appPath = "/app";
const callPath = "/_/BardChatUi/data/batchexecute";
const voices = [
  ["orbit", "en", "Orbit", "Energetic", ["a sample"], "male", "bye", false, false],
  ["koda", "en", "Koda", null, ["a sample"], null, "bye", false, false],
];

const app = (values) =>
  new Response(`<script>window.WIZ_global_data = ${JSON.stringify(values)};</script>`);
const signedIn = () => app({ cfb2h: "build-1", FdrFJe: "-42", SNlM0e: token });
// The token stands on a line of its own, which must stay in the page.
const answering =
  (...answer) =>
  () =>
    new Response(
      [
        ")]}'",
        "",
        "512",
        JSON.stringify([["wrb.fr", "ehqUIc", ...answer, "generic"], ["di", 42]]),
        "25",
        JSON.stringify([["e", 4, null, null, token]]),
      ].join("\n"),
    );

const scenarios = {
  signedIn: {},
  signedOut: { app: () => app({ cfb2h: "build-1", FdrFJe: "-42" }) },
  // The sign-in ended after the page was made.
  signedOutMeanwhile: { call: answering(null, null, null, [7]) },
  appRefused: { app: () => new Response(token, { status: 500 }) },
  callRefused: { call: () => new Response(token, { status: 400 }) },
  // The app in place of the answer; it holds the token.
  pageInsteadOfAnswer: { call: signedIn },
  offline: { app: () => Promise.reject(new TypeError("Failed to fetch")) },
  elsewhere: { origin: "https://accounts.google.com" },
};

const scenario = scenarios[process.argv[2]];
const list = JSON.stringify([voices, ["orbit", "en", "Hi."]]);
const services = {
  [appPath]: scenario.app ?? signedIn,
  [callPath]: scenario.call ?? answering(list, null, null, null),
};
const requests = [];

async function answer(address, { method = "GET", body, redirect }) {
  const url = new URL(address, "https://gemini.google.com");
  const sent = Object.fromEntries(new URLSearchParams(body ?? ""));
  requests.push({
    method,
    path: url.pathname,
    query: Object.fromEntries(url.searchParams),
    hasToken: sent.at === token,
    calls: sent["f.req"] ?? null,
    isRedirectRefused: redirect === "error",
  });
  return services[url.pathname]();
}

const world = createContext({
  location: { origin: scenario.origin ?? "https://gemini.google.com" },
  fetch: answer,
  URLSearchParams,
  AbortController,
  performance,
  reportRequests: () => JSON.stringify(requests),
});

for await (const line of createInterface({ input: process.stdin })) {
  const given = runInContext(JSON.parse(line), world);
  console.log(JSON.stringify(given));
}
process.exit();
