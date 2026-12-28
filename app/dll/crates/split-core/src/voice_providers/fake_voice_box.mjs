// Edge's voice box as the picker's script sees it, with a voice of each provider. Takes the script, a
// function of the services that are on, as a JSON string; plays the scenario named on the command
// line and prints what the box shows after each step, a JSON list.
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const microsoftVoice = "Microsoft Ava - English (United States)";
// Each ends with its provider's invisible tag (`Service::name_tag`).
const googleVoice = "Nova (Calm)\u2063";
const otherGoogleVoice = "Orbit (Warm)\u2063";
const claudeVoice = "Airy\u2062";
const chatgptVoice = "Sol (Savvy and relaxed)\u2064";

class FakeElement extends EventTarget {
  children = [];
  dataset = {};
  parent = null;

  append(...added) {
    this.insertAt(this.children.length, added);
  }

  prepend(...added) {
    this.insertAt(0, added);
  }

  insertAt(index, added) {
    this.children.splice(index, 0, ...added);
    for (const child of added) {
      child.parent = this;
    }
  }

  remove() {
    this.parent.children = this.parent.children.filter((child) => child !== this);
  }

  setAttribute() {}

  matches() {
    return false;
  }
}

class FakeOption extends FakeElement {
  disabled = false;

  set selected(isSelected) {
    this.parent.shownOption = isSelected ? this : null;
  }
}

class FakeSelect extends FakeElement {
  shownOption = null;

  get options() {
    return this.children.filter((child) => child instanceof FakeOption);
  }

  get selectedOptions() {
    return [this.shownOption].filter(Boolean);
  }

  get value() {
    return this.shownOption?.value ?? "";
  }

  set value(wanted) {
    this.shownOption = this.options.find(({ value }) => value === wanted) ?? null;
  }

  // As a user does.
  pick(value) {
    this.value = value;
    this.dispatchEvent(new Event("change"));
  }

  // As a letter typed on the closed list does: the next enabled option, displayed or not.
  type(letter) {
    const start = this.options.indexOf(this.shownOption) + 1;
    const inTurn = [...this.options.slice(start), ...this.options.slice(0, start)];
    const found = inTurn.find(({ disabled, value }) => !disabled && value.startsWith(letter));
    if (found && found !== this.shownOption) {
      this.pick(found.value);
    }
  }
}

const elements = { option: FakeOption, select: FakeSelect };
const createElement = (tag) => new (elements[tag] ?? FakeElement)();

const voices = Object.assign(new FakeSelect(), { id: "Voices", ariaLabel: "Choose a voice" });
const fillVoices = () => {
  voices.children = voices.children.filter(({ value }) => !value);
  voices.append(...[microsoftVoice, googleVoice, claudeVoice, chatgptVoice].map((value) => Object.assign(new FakeOption(), { value })));
};
fillVoices();
voices.value = microsoftVoice;
const container = new FakeElement();
container.append(voices);
voices.closest = () => container;

let stateWatcher;
const pane = {
  voiceOptionsPaneState: { currentVoiceURI: microsoftVoice },
  shadowRoot: { querySelector: () => voices, adoptedStyleSheets: [] },
  $fastController: {
    subscribe: (watcher) => {
      stateWatcher = watcher;
    },
    unsubscribe: () => {
      stateWatcher = undefined;
    },
  },
};
const document = Object.assign(new EventTarget(), {
  createElement,
  createElementNS: createElement,
  querySelector: () => pane,
});

class FakeStyleSheet {
  replaceSync() {}
}
let tellOfNewVoices;
class FakeObserver {
  constructor(callback) {
    tellOfNewVoices = callback;
  }

  observe() {}
  disconnect() {}
}
const world = createContext({
  document,
  AbortController,
  CSS: { escape: (text) => text },
  CSSStyleSheet: FakeStyleSheet,
  Event,
  MutationObserver: FakeObserver,
});

const picker = () => container.children.flatMap(({ children }) => children).find((child) => child instanceof FakeSelect);
const useVoice = (voice) => {
  pane.voiceOptionsPaneState = { currentVoiceURI: voice };
  stateWatcher?.handleChange();
};
// As Edge does: a voice picked in its list is the one in use from then on.
voices.addEventListener("change", () => useVoice(voices.value));
// The voice in use before a box is looked at.
const startWith = (voice) => {
  voices.value = voice;
  useVoice(voice);
};

const script = JSON.parse(readFileSync(process.stdin.fd, "utf8"));
const offer = (...services) => runInContext(`(${script})(${JSON.stringify(services)})`, world);

const scenarios = {
  browses: [
    () => offer("Google", "Claude"),
    () => picker().pick("Google"),
    () => picker().pick("Microsoft"),
    () => picker().pick("Claude"),
    () => voices.pick(claudeVoice),
  ],
  allProviders: [
    () => offer("Google", "Claude", "ChatGPT"),
    () => picker().pick("ChatGPT"),
    () => voices.pick(chatgptVoice),
    () => picker().pick("Claude"),
    () => voices.type("A"),
  ],
  withoutVoices: [
    () => {
      voices.children = voices.children.filter(({ value }) => value !== chatgptVoice);
    },
    () => offer("ChatGPT"),
    () => picker().pick("ChatGPT"),
    () => picker().pick("Microsoft"),
  ],
  hides: [
    () => offer("Google"),
    () => picker().pick("Google"),
    () => document.dispatchEvent(new Event("visibilitychange")),
  ],
  followsEdge: [
    () => offer("Google"),
    () => useVoice(googleVoice),
    () => picker().pick("Microsoft"),
    () => useVoice(googleVoice),
  ],
  goesBack: [
    () => {
      voices.append(Object.assign(new FakeOption(), { value: otherGoogleVoice }));
    },
    () => offer("Google"),
    () => picker().pick("Google"),
    () => voices.pick(otherGoogleVoice),
    () => picker().pick("Microsoft"),
    () => offer("Google"),
    () => picker().pick("Google"),
  ],
  knowsNoMicrosoftVoice: [
    () => startWith(googleVoice),
    () => offer("Google"),
    () => picker().pick("Microsoft"),
    () => document.dispatchEvent(new Event("visibilitychange")),
  ],
  leaves: [() => offer("Google"), () => picker().pick("Google"), () => offer()],
  types: [
    () => offer("Google", "Claude"),
    () => voices.type("A"),
    () => voices.type("N"),
    () => {
      fillVoices();
      voices.value = microsoftVoice;
      tellOfNewVoices();
      voices.type("A");
    },
    () => picker().pick("Claude"),
    () => voices.type("N"),
    () => voices.type("A"),
  ],
};

const shown = () => ({
  providers: picker()?.options.map(({ value }) => value) ?? [],
  provider: picker()?.value ?? null,
  voice: voices.shownOption?.textContent ?? voices.value,
  voiceCount: voices.options.filter(({ disabled }) => !disabled).length,
});
const steps = scenarios[process.argv[2]].map((step) => {
  step();
  return shown();
});
console.log(JSON.stringify(steps));
