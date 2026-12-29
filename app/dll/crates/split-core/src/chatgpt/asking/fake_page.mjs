// What the page script finds in a page of chatgpt.com, with a made-up service behind it. The tokens are
// made up; the test looks for them in every answer.
const pieceCount = 20;
const framesPerPiece = 3;
// 24 kHz mono at 128 kbps.
const frame = new Uint8Array(384);
frame.set([0xff, 0xf3, 0xc4, 0xc4]);
const tokenMark = "secret-token-";
const voices = {
  selected: "glimmer",
  voices: [
    {
      voice: "fathom",
      name: "Arbor",
      description: "Easygoing and versatile",
      accent: "American",
      preview_url: `https://chatgpt.com/preview?${tokenMark}`,
    },
    { voice: "glimmer", name: "Sol", description: "Savvy and relaxed", accent: null },
  ],
};

const requests = [];
let clock = 0;
let tokenCount = 0;
let accountVoice = voices.selected;

const mp3 = { "Content-Type": "audio/mpeg", "OAI-Read-Aloud-Model": "latest" };
const html = { "Content-Type": "text/html" };
const refusing = (status, headers = html) => () =>
  new Response(`<html>${tokenMark}1</html>`, { status, headers });

// Sound that comes piece by piece, then `finish`.
function speaking(finish, count = pieceCount) {
  return ({ signal }) => {
    let sent = 0;
    const body = new ReadableStream({
      start(controller) {
        signal.addEventListener("abort", () => controller.error(signal.reason));
      },
      async pull(controller) {
        await new Promise((resolve) => setTimeout(resolve, 2));
        if (signal.aborted) {
          return;
        }
        if (sent === count) {
          await finish(controller);
          return;
        }
        sent++;
        const piece = new Uint8Array(frame.length * framesPerPiece);
        for (let i = 0; i < framesPerPiece; i++) {
          piece.set(frame, i * frame.length);
        }
        controller.enqueue(piece);
      },
    });
    return new Response(body, { headers: mp3 });
  };
}

const speak = speaking((controller) => controller.close());
const hang = ({ signal }) =>
  new Promise((_resolve, reject) => {
    signal.addEventListener("abort", () => reject(signal.reason));
  });
const signIn = () => {
  tokenCount++;
  return Response.json({
    user: { email: "made@up" },
    account: { id: "made-up-account" },
    accessToken: tokenMark + tokenCount,
  });
};
const setAccountVoice = ({ query }) => {
  accountVoice = query.value;
  return Response.json({});
};
// Refuses every token before this one.
const speakFrom = (firstGoodToken) => (request) =>
  request.token < firstGoodToken ? refusing(401)() : speak(request);

const sessionPath = "/api/auth/session";
const settingPath = "/backend-api/settings/account_user_setting";
const speechPath = "/backend-api/read-aloud/synthesize";

const scenarios = {
  speaks: {},
  // The first token serves one text and is then out of date.
  tokenExpires: {
    speech(request) {
      const isFirst = requests.filter(({ path }) => path === speechPath).length === 1;
      return isFirst ? speak(request) : speakFrom(2)(request);
    },
  },
  tokenNeverGood: { speech: speakFrom(Infinity) },
  signedOut: { session: () => Response.json({ WARNING_BANNER: "do not share" }) },
  sessionRefused: { session: refusing(403) },
  sessionChallenged: { session: refusing(403, { ...html, "cf-mitigated": "challenge" }) },
  forbidden: { speech: refusing(403) },
  limit: { speech: refusing(429) },
  broken: { speech: refusing(500) },
  badText: { speech: refusing(400) },
  voiceNotSet: { setting: refusing(403) },
  // The first change takes long, and is made also when the page no longer waits for it.
  firstVoiceSlow: {
    setting(request) {
      const isFirst = requests.filter(({ path }) => path === settingPath).length === 1;
      const change = new Promise((resolve) => {
        setTimeout(() => resolve(setAccountVoice(request)), isFirst ? 200 : 0);
      });
      return Promise.race([change, hang(request)]);
    },
  },
  challenged: { speech: refusing(403, { ...html, "cf-mitigated": "challenge" }) },
  // The site's own page in place of the sound; it holds the token.
  pageInsteadOfSound: { speech: refusing(200) },
  noMp3: {
    speech: () => new Response("RIFF no such thing", { headers: { "Content-Type": "audio/wav" } }),
  },
  empty: { speech: () => new Response("", { headers: mp3 }) },
  cut: { speech: speaking((controller) => controller.error(new TypeError("network error")), 2) },
  hangs: { speech: hang },
  hangsInTheMiddle: { speech: speaking(() => new Promise(() => {}), 2) },
  offline: { session: () => Promise.reject(new TypeError("Failed to fetch")) },
  elsewhere: { origin: "https://example.com" },
  // So long passes that nobody can be waiting any more.
  abandonedAtAnswer: {
    speech(request) {
      clock += 20_000;
      return speak(request);
    },
  },
  voicesRefused: { voices: refusing(403) },
  voicesChanged: { voices: () => Response.json({ other: [] }) },
};

const scenario = scenarios[process.argv[2]];
const services = {
  [sessionPath]: scenario.session ?? signIn,
  [settingPath]: scenario.setting ?? setAccountVoice,
  [speechPath]: scenario.speech ?? speak,
  "/backend-api/settings/voices": scenario.voices ?? (() => Response.json(voices)),
};

async function answer(address, { method = "GET", headers = {}, body, signal, redirect }) {
  const url = new URL(address, "https://chatgpt.com");
  const sent = new Headers(headers);
  const [, token] = (sent.get("Authorization") ?? "").split(tokenMark);
  const request = {
    path: url.pathname,
    query: Object.fromEntries(url.searchParams),
    method,
    // Which of the made-up tokens, by its number.
    token: token ? Number(token) : null,
    account: sent.get("ChatGPT-Account-ID"),
    model: sent.get("OAI-Read-Aloud-Model"),
    // The service reads a text in the voice that is set by then.
    accountVoice,
    body: body ? JSON.parse(body) : null,
    isAborted: false,
    isRedirectRefused: redirect === "error",
  };
  requests.push(request);
  signal.addEventListener("abort", () => {
    request.isAborted = true;
  });
  return services[url.pathname]({ ...request, signal });
}

export const globals = {
  location: { origin: scenario.origin ?? "https://chatgpt.com" },
  fetch: answer,
  performance: { now: () => clock },
  // For the test: what reached the service, and a minute that goes by.
  reportRequests: () => JSON.stringify(requests),
  waitAMinute() {
    clock += 60_000;
    return "";
  },
};
