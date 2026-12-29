// What the page script finds in a page of claude.ai, with a made-up service behind it.
const packetCount = 60;
const soundPacket = Uint8Array.of(0x78, 1, 2, 3);
const organizations = [
  { uuid: "api", capabilities: ["api"] },
  { uuid: "chats", capabilities: ["chat", "claude_max"] },
];

// What the site hands its app as it starts, the account with it. A setting is named by a hash.
const startWith = (voicesSetting) => ({
  account: { email_address: "made@up" },
  growthbook: { features: { 1: { defaultValue: "not the organization's" } } },
  org_growthbook: { features: { 1: { defaultValue: "another setting" }, ...voicesSetting } },
});
const spanish = {
  code: "es-419",
  display_name: "Español",
  voices: [
    { id: "es-luz", display_name: "Luz", gender: "female", preview_url: "https://made.up/luz" },
    { display_name: "without an id" },
  ],
};
const english = { code: "en", display_name: "English", voices: [{ id: "plain", display_name: "Plain" }] };
const listing = (...languages) => ({ speech_input: { supported_languages: languages } });
const voicesHash = "3144359428";
const forced = { [voicesHash]: { defaultValue: null, rules: [{ id: "a" }, { force: listing(english, spanish) }] } };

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
  onlySpanish: { start: startWith({ [voicesHash]: { defaultValue: listing(spanish) } }) },
  noVoices: { start: startWith({}) },
  startRefused: { startStatus: 500 },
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
const addresses = [];
let clock = 0;

function answerFor(address, options) {
  addresses.push(address);
  if (scenario.fetch) {
    return scenario.fetch(address, options);
  }
  const isStart = address.startsWith("/edge-api/bootstrap/");
  return isStart
    ? answering(scenario.startStatus ?? 200, scenario.start ?? startWith(forced))()
    : answering(200, organizations)();
}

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

export const globals = {
  location: { origin },
  fetch: answerFor,
  WebSocket: FakeSocket,
  URL,
  URLSearchParams,
  btoa,
  performance: { now: () => clock },
  reportAddresses: () => JSON.stringify(addresses),
  reportSockets: () => JSON.stringify(sockets.map((socket) => socket.report())),
};
