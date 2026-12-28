// A page of claude.ai as the page script sees it, with a made-up service behind it. Takes scripts as
// JSON strings, a line each, and answers each with what it gives, as Edge would: at once, with a
// promise left alone.
import { createInterface } from "node:readline";
import { createContext, runInContext } from "node:vm";

const packetCount = 60;
const soundPacket = Uint8Array.of(0x78, 1, 2, 3);
const organizations = [
  { uuid: "api", capabilities: ["api"] },
  { uuid: "chats", capabilities: ["chat", "claude_max"] },
];

function answering(status, body, headers = {}) {
  return async () => ({
    ok: status === 200,
    status,
    headers: new Headers(headers),
    json: async () => body,
  });
}

function speak(socket) {
  let sent = 0;
  const timer = setInterval(() => {
    for (let i = 0; i < 10; i++) {
      socket.receive(soundPacket.buffer);
      sent++;
    }
    if (sent === packetCount) {
      clearInterval(timer);
      socket.receive(JSON.stringify({ type: "SpeechComplete", audio_sent_ms: packetCount * 20 }));
      socket.disconnect(1000);
    }
  }, 5);
}

const scenarios = {
  speaks: { onText: speak },
  signedOut: { fetch: answering(403, { type: "error" }) },
  challenged: { fetch: answering(403, "", { "cf-mitigated": "challenge" }) },
  noPlan: { fetch: answering(200, [organizations[0]]) },
  offline: { fetch: async () => Promise.reject(new TypeError("Failed to fetch")) },
  elsewhere: { origin: "https://example.com" },
  refusesSocket: { onConnect: (socket) => socket.disconnect(1006) },
  unknownBackend: {
    onConnect(socket) {
      if (socket.url.searchParams.has("speech_backend")) {
        socket.disconnect(4421);
      } else {
        socket.open();
      }
    },
    onText: speak,
  },
  limit: {
    onText: (socket) =>
      socket.receive(JSON.stringify({ type: "SpeechError", error_code: "limit", limit: 1 })),
  },
  breaksOff: {
    onText(socket) {
      socket.receive(soundPacket.buffer);
      socket.disconnect(1006);
    },
  },
  silent: {},
  completesWithoutSound: {
    onText: (socket) =>
      socket.receive(JSON.stringify({ type: "SpeechComplete", audio_sent_ms: 0 })),
  },
  severalOrganizations: {
    fetch: answering(200, [...organizations, { uuid: "employer", capabilities: ["chat"] }]),
  },
  // So long passes between a drain and the sound that nobody can be waiting any more.
  abandoned: {
    onText(socket) {
      clock += 20_000;
      socket.receive(soundPacket.buffer);
    },
  },
  // The same while the organization is looked up, and while the connection is made.
  abandonedAtLookup: {
    async fetch() {
      clock += 20_000;
      return answering(200, organizations)();
    },
  },
  abandonedAtHandshake: {
    onConnect(socket) {
      clock += 20_000;
      socket.open();
      socket.receive(JSON.stringify({ type: "hello" }));
    },
  },
};

const scenario = scenarios[process.argv[2]];
const origin = scenario.origin ?? "https://claude.ai";
const sockets = [];
let clock = 0;

class FakeSocket {
  static OPEN = 1;
  static #CLOSED = 3;
  readyState = 0;
  #sent = [];
  #isClosed = false;

  constructor(url) {
    this.url = new URL(url);
    sockets.push(this);
    const connect = scenario.onConnect ?? ((socket) => socket.open());
    setTimeout(() => connect(this), 1);
  }

  open() {
    this.readyState = FakeSocket.OPEN;
  }

  send(text) {
    this.#sent.push(JSON.parse(text));
    if (this.#sent.at(-1).type === "close_stream") {
      setTimeout(() => scenario.onText?.(this), 1);
    }
  }

  receive(data) {
    if (!this.#isClosed) {
      this.onmessage?.({ data });
    }
  }

  close() {
    this.disconnect(1005);
  }

  disconnect(code) {
    if (!this.#isClosed) {
      this.#isClosed = true;
      this.readyState = FakeSocket.#CLOSED;
      setTimeout(() => this.onclose?.({ code }), 1);
    }
  }

  // For the test: what reached the service.
  report() {
    return {
      address: this.url.origin + this.url.pathname,
      query: Object.fromEntries(this.url.searchParams),
      sent: this.#sent,
      isClosed: this.#isClosed,
    };
  }
}

const world = createContext({
  location: { origin },
  fetch: scenario.fetch ?? answering(200, organizations),
  WebSocket: FakeSocket,
  URL,
  URLSearchParams,
  AbortController,
  btoa,
  performance: { now: () => clock },
  reportSockets: () => JSON.stringify(sockets.map((socket) => socket.report())),
});

for await (const line of createInterface({ input: process.stdin })) {
  const answer = runInContext(JSON.parse(line), world);
  console.log(JSON.stringify(answer));
}
process.exit();
