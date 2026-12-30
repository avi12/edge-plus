// Edge's voice box as the picker's script sees it, with a voice of each provider. Takes the script, a
// function of the services that are on, as a JSON string; plays the scenario named on the command
// line and prints what the box shows after each step, a JSON list.
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const microsoftVoice = "Microsoft Ava - English (United States)";
// Each ends with its provider's invisible tag (`Service::name_tag`).
const googleVoice = "Nova (Calm)\u2063";
const otherGoogleVoice = "Orbit (Warm)\u2063";
const claudeVoice = "Airy \u00B7 English\u2062";
const otherClaudeVoice = "Glassy \u00B7 Female \u00B7 English\u2062";
const frenchVoice = "Calm \u00B7 Female \u00B7 French\u2062";
const otherFrenchVoice = "Bright \u00B7 Male \u00B7 French\u2062";
const canadianVoice = "Calm \u00B7 Female \u00B7 French (Canada)\u2062";
const chatgptVoice = "Sol (Savvy and relaxed)\u2064";
const ariaVoice = "Microsoft Aria Online (Natural) - English (United States)";
const guyVoice = "Microsoft Guy Online (Natural) - English (United States)";
const hebrewVoice = "Microsoft \u05D4\u05D9\u05DC\u05D4 Online (Natural) - Hebrew (Israel)";

// How often a label was set or taken away in this step.
let labelChanges = 0;
// Whether the last key pressed in the text box was kept from Edge's own box.
let isKeyTaken = false;

class FakeElement extends EventTarget {
  attributes = new Map();
  children = [];
  dataset = {};
  parent = null;

  append(...added) {
    this.insertAt(this.children.length, added);
  }

  get firstElementChild() {
    return this.children[0] ?? null;
  }

  replaceChildren(...wanted) {
    this.children = [];
    this.append(...wanted);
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

  getAttribute(name) {
    return this.attributes.get(name) ?? null;
  }

  setAttribute(name, value) {
    this.attributes.set(name, value);
  }

  removeAttribute(name) {
    this.attributes.delete(name);
  }

  matches(selector) {
    return selector === ":popover-open" && this.isOpen;
  }

  // The list of languages is a popover.
  isOpen = false;

  showPopover() {
    this.isOpen = true;
  }

  hidePopover() {
    this.isOpen = false;
  }

  get nextElementSibling() {
    return this.parent.children[this.parent.children.indexOf(this) + 1] ?? null;
  }

  get previousElementSibling() {
    return this.parent.children[this.parent.children.indexOf(this) - 1] ?? null;
  }

  closest() {
    return this;
  }

  scrollIntoView() {}
}

// One on a child, as its parent hears of it.
class ClickOn extends Event {
  constructor(clicked) {
    super("click");
    this.clicked = clicked;
  }

  get target() {
    return this.clicked;
  }
}

class FakeInput extends FakeElement {
  value = "";
  isFocused = false;

  matches(selector) {
    return selector === ":focus" && this.isFocused;
  }

  select() {}

  focus() {
    this.isFocused = true;
    this.dispatchEvent(new Event("focus"));
  }

  blur() {
    this.isFocused = false;
    this.dispatchEvent(new Event("blur"));
  }

  write(text) {
    if (!this.isFocused) {
      this.focus();
    }
    this.value = text;
    this.dispatchEvent(new Event("input"));
  }

  press(key) {
    const event = Object.assign(new Event("keydown", { cancelable: true }), { key });
    this.dispatchEvent(event);
    isKeyTaken = event.defaultPrevented;
  }
}

class FakeOption extends FakeElement {
  disabled = false;

  setAttribute(name, value) {
    labelChanges++;
    super.setAttribute(name, value);
  }

  removeAttribute(name) {
    labelChanges++;
    super.removeAttribute(name);
  }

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

const elements = { input: FakeInput, option: FakeOption, select: FakeSelect };
const createElement = (tag) => new (elements[tag] ?? FakeElement)();

const voices = Object.assign(new FakeSelect(), { id: "Voices", ariaLabel: "Choose a voice" });
const writeVoice = (option, voice) => Object.assign(option, { value: voice, textContent: voice });
const addVoices = (...added) => voices.append(...added.map((voice) => writeVoice(new FakeOption(), voice)));
const fillVoices = () => {
  voices.children = voices.children.filter(({ value }) => !value);
  addVoices(microsoftVoice, googleVoice, claudeVoice, chatgptVoice);
};
const voiceOptions = () => voices.options.filter(({ value }) => value);
// As Edge does when its list changes: an option there is takes another voice.
const reuseOptions = () => {
  const options = voiceOptions();
  const inReverse = options.map(({ value }) => value).reverse();
  for (const [i, option] of options.entries()) {
    writeVoice(option, inReverse[i]);
  }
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
  hidden: false,
  hasFocus: () => true,
  createElement,
  createElementNS: createElement,
  querySelector: () => pane,
});

const setHidden = (isHidden) => {
  document.hidden = isHidden;
  document.dispatchEvent(new Event("visibilitychange"));
};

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
class FakeUtterance {
  constructor(text) {
    this.text = text;
  }
}
const notes = {
  boxName: "the box",
  layout: "layout",
  output: "output",
  connect: "connect",
};
// What the DLL was told in this step.
let toldLayouts = [];
let toldOfOutput = [];
let toldToConnect = [];
const speechSynthesis = {
  preload: (_queue, [{ text, lang }]) => {
    if (lang === notes.output) {
      toldOfOutput.push(text);
    } else if (lang === notes.layout) {
      toldLayouts.push(text);
    } else {
      toldToConnect.push(text);
    }
  },
};
// The one that waits runs at the end of its step.
let waiting = null;
const runWaiting = () => {
  waiting?.();
  waiting = null;
};
const world = createContext({
  document,
  AbortController,
  CSS: { escape: (text) => text },
  CSSStyleSheet: FakeStyleSheet,
  Event,
  MutationObserver: FakeObserver,
  SpeechSynthesisUtterance: FakeUtterance,
  speechSynthesis,
  setTimeout: (callback) => {
    waiting = callback;
  },
  clearTimeout: () => {
    waiting = null;
  },
});

// Ours, from the top.
const addedLists = () => container.children.flatMap(({ children }) => children).filter((child) => child instanceof FakeSelect);
const picker = () => addedLists().find(({ ariaLabel }) => ariaLabel === "Provider");
const outputList = () => addedLists().find(({ ariaLabel }) => ariaLabel === "Audio output");
const languageField = () => {
  const [field, languages] =
    container.children.find(({ children, hidden }) => !hidden && children[1]?.className === "edge-plus-language")?.children.slice(1) ?? [];
  return field && { input: field.children[0], arrow: field.children[1], languages };
};
const addLanguages = () => addVoices(otherClaudeVoice, canadianVoice, frenchVoice, otherFrenchVoice);
const connectButton = () =>
  container.children.find(({ className, hidden }) => className === "edge-plus-connect" && !hidden)?.children[0];
const connect = () => connectButton().dispatchEvent(new Event("click"));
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

const { script, showAccountsFunction, showOutputsFunction } = JSON.parse(readFileSync(process.stdin.fd, "utf8"));
let edgeVoiceDetails = {};
let outputs = null;
let accounts = { signedOut: [], canConnect: true };
const offer = (...services) => {
  const given = [services, accounts, notes, edgeVoiceDetails, outputs].map((value) => JSON.stringify(value));
  runInContext(`(${script})(${given.join(", ")})`, world);
};
const showSignedOut = (...signedOut) => {
  accounts = { ...accounts, signedOut };
  runInContext(`${showAccountsFunction}(${JSON.stringify(accounts)})`, world);
};
const removeVoices = (...gone) => {
  voices.children = voices.children.filter(({ value }) => !gone.includes(value));
};
const windowsDefault = { id: "default", name: "Windows default" };
const headset = { id: "{headset}", name: "Headset" };
const showOutputs = (inUse, ...listed) => {
  outputs = { inUse, outputs: listed };
  runInContext(`${showOutputsFunction}(${JSON.stringify(outputs)})`, world);
};

const scenarios = {
  browses: [
    () => offer("Google", "Anthropic"),
    () => picker().pick("Google"),
    () => picker().pick("Microsoft"),
    () => picker().pick("Anthropic"),
    () => voices.pick(claudeVoice),
  ],
  allProviders: [
    () => offer("Google", "Anthropic", "OpenAI"),
    () => picker().pick("OpenAI"),
    () => voices.pick(chatgptVoice),
    () => picker().pick("Anthropic"),
    () => voices.type("A"),
  ],
  withoutVoices: [
    () => removeVoices(chatgptVoice),
    () => offer("OpenAI"),
    () => picker().pick("OpenAI"),
    () => picker().pick("Microsoft"),
  ],
  // The service is asked as the box is shown, and answers later; then somebody signs in.
  connects: [
    () => {
      removeVoices(claudeVoice, googleVoice);
      offer("Google", "Anthropic");
    },
    () => picker().pick("Anthropic"),
    () => showSignedOut("Anthropic"),
    () => offer("Google", "Anthropic"),
    () => connect(),
    () => {
      addVoices(claudeVoice);
      showSignedOut();
    },
    () => picker().pick("Anthropic"),
    // The sign-in ends: an open reader still lists the voice, and reads on with another.
    () => {
      showSignedOut("Anthropic");
      useVoice(microsoftVoice);
    },
  ],
  isPrivate: [
    () => {
      accounts = { signedOut: ["OpenAI"], canConnect: false };
      removeVoices(chatgptVoice);
      offer("Anthropic", "OpenAI");
    },
    () => picker().pick("Anthropic"),
    () => picker().pick("OpenAI"),
  ],
  languages: [
    () => {
      addLanguages();
      offer("Google", "Anthropic");
    },
    () => picker().pick("Google"),
    () => picker().pick("Anthropic"),
    () => languageField().input.focus(),
    () => languageField().arrow.dispatchEvent(new Event("click")),
    () => languageField().input.press("ArrowDown"),
    () => languageField().input.press("Enter"),
    () => voices.pick(otherFrenchVoice),
    () => picker().pick("Microsoft"),
    () => picker().pick("Anthropic"),
    () => useVoice(canadianVoice),
  ],
  typesLanguage: [
    () => {
      addLanguages();
      offer("Anthropic");
      picker().pick("Anthropic");
    },
    () => languageField().input.write("CANA"),
    () => languageField().input.press("Escape"),
    () => languageField().input.press("Escape"),
    () => languageField().input.blur(),
    () => languageField().input.write("fren"),
    () => tellOfNewVoices(),
    () => languageField().input.press("ArrowDown"),
    () => languageField().input.press("ArrowDown"),
    () => languageField().input.press("ArrowUp"),
    () => languageField().input.write("french"),
    () => languageField().input.blur(),
    () => languageField().input.write("Klingon"),
    () => languageField().input.press("Enter"),
    () => languageField().input.blur(),
    () => languageField().input.write(""),
    () => {
      const { languages } = languageField();
      const [english] = languages.children;
      languages.dispatchEvent(new ClickOn(english));
    },
  ],
  opensAnew: [
    () => {
      offer("Google");
      useVoice(googleVoice);
    },
  ],
  hides: [
    () => offer("Google"),
    () => picker().pick("Google"),
    () => setHidden(true),
    () => setHidden(false),
  ],
  isMadeHidden: [
    () => {
      document.hidden = true;
      offer("Google");
    },
    () => setHidden(false),
  ],
  followsEdge: [
    () => offer("Google"),
    () => useVoice(googleVoice),
    () => picker().pick("Microsoft"),
    () => useVoice(googleVoice),
  ],
  goesBack: [
    () => {
      addVoices(otherGoogleVoice);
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
    () => setHidden(false),
  ],
  leaves: [() => offer("Google"), () => picker().pick("Google"), () => offer()],
  types: [
    () => offer("Google", "Anthropic"),
    () => voices.type("A"),
    () => voices.type("N"),
    () => {
      fillVoices();
      voices.value = microsoftVoice;
      tellOfNewVoices();
      voices.type("A");
    },
    () => picker().pick("Anthropic"),
    () => voices.type("N"),
    () => voices.type("A"),
  ],
  words: [
    () => {
      addVoices(ariaVoice, guyVoice, hebrewVoice);
      offer("Google");
    },
    () => {
      edgeVoiceDetails = {
        [ariaVoice]: "Female \u00B7 Positive \u00B7 Confident",
        [hebrewVoice]: "Female \u00B7 Friendly",
        // What the object the script is given inherits.
        ["__proto__"]: { [guyVoice]: "Inherited" },
      };
      offer("Google");
    },
    () => tellOfNewVoices(),
    () => {
      reuseOptions();
      tellOfNewVoices();
    },
    () => {
      fillVoices();
      addVoices(ariaVoice, guyVoice, hebrewVoice);
      tellOfNewVoices();
    },
    () => offer(),
  ],
  outputs: [
    () => showOutputs("default", windowsDefault, headset),
    () => offer("Google"),
    () => outputList().pick(headset.id),
    // Unplugged, and plugged in again.
    () => showOutputs("default", windowsDefault),
    () => showOutputs(headset.id, windowsDefault, headset),
    () => {
      outputs = null;
      offer("Google");
    },
    () => showOutputs(headset.id, windowsDefault, headset),
    () => offer(),
  ],
};

const shownLanguage = () => {
  const field = languageField();
  if (!field) {
    return null;
  }
  const options = field.languages.isOpen ? field.languages.children : [];
  return {
    text: field.input.value,
    listed: options.map(({ textContent }) => textContent),
    active: options.find(({ ariaSelected }) => ariaSelected === "true")?.textContent ?? null,
    isKeyTaken,
  };
};
const shown = () => ({
  language: shownLanguage(),
  providers: picker()?.options.map(({ value }) => value) ?? [],
  provider: picker()?.value ?? null,
  voice: voices.shownOption?.textContent ?? voices.value,
  voiceCount: voices.options.filter(({ disabled }) => !disabled).length,
  toldLayouts,
  canConnect: Boolean(connectButton()),
  toldToConnect,
  outputs: outputList()?.options.map(({ value, children: [{ textContent }] }) => `${value} ${textContent}`) ?? [],
  output: outputList()?.value ?? null,
  toldOfOutput,
  rows: voiceOptions().map((option) => ({ value: option.value, text: option.textContent, label: option.getAttribute("label") })),
  labelChanges,
});
const steps = scenarios[process.argv[2]].map((step) => {
  toldLayouts = [];
  toldToConnect = [];
  toldOfOutput = [];
  labelChanges = 0;
  isKeyTaken = false;
  step();
  runWaiting();
  return shown();
});
console.log(JSON.stringify(steps));
