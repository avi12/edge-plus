// Edge's voice box as the picker's script sees it, with a voice of each provider. Takes the script, a
// function of the services that are on, as a JSON string; plays the scenario named on the command
// line and prints what the box shows after each step, a JSON list.
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";
import { ClickOn, FakeElement, FakeOption, FakeSelect, createElement, seen } from "./fake_elements.mjs";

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
const australianVoice = "Microsoft William Online (Natural) - English (Australia)";
const hebrewWindowsVoice = "Microsoft Asaf - Hebrew (Israel)";
const catalanVoice = "Microsoft Joana Online (Natural) - Catalan";
// Those of other speech engines, which may state their language in any way.
const oddVoices = ["Robot - Underscored", "Robot - Unstated", "Robot - Nonsense"];
const edgesLanguages = {
  Underscored: "ca_ES",
  Unstated: "",
  Nonsense: "4_you",
  "English (Australia)": "en-AU",
  "English (United States)": "en-US",
  "Hebrew (Israel)": "he-IL",
  Catalan: "ca-ES",
};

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

// The one of the page that is read, which every added voice is said to have.
let pageLanguage = "en-US";
const languageOf = (voice) => edgesLanguages[voice.split(" - ")[1]] ?? pageLanguage;
let stateWatcher;
const stateWith = (currentVoiceURI) => ({
  currentVoiceURI,
  supportedVoices: voiceOptions().map(({ value }) => ({ uri: value, name: value, lang: languageOf(value) })),
});
const pane = {
  voiceOptionsPaneState: stateWith(microsoftVoice),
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
// In English, whatever language this machine has.
class EnglishNames extends Intl.DisplayNames {
  constructor(_locales, options) {
    super("en", options);
  }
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
  switchAccount: "switch",
};
// What the DLL was told in this step.
let toldLayouts = [];
let toldOfOutput = [];
let toldToConnect = [];
let toldToSwitch = [];
const speechSynthesis = {
  preload: (_queue, [{ text, lang }]) => {
    if (lang === notes.output) {
      toldOfOutput.push(text);
    } else if (lang === notes.layout) {
      toldLayouts.push(text);
    } else if (lang === notes.switchAccount) {
      toldToSwitch.push(text);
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
  Intl: { DisplayNames: EnglishNames },
  navigator: { languages: ["en-US", "he"] },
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
const accountRow = () => container.children.find(({ className, hidden }) => className === "edge-plus-account" && !hidden);
const switchButton = () => accountRow()?.children.at(-1)?.children[1];
const shownAccount = () => {
  const row = accountRow();
  if (!row) {
    return null;
  }
  const words = row.children.at(-1);
  const badge = row.children.length > 1 ? row.children[0] : undefined;
  return {
    badge: badge?.children[0]?.src ?? badge?.textContent ?? null,
    text: words?.children[0].textContent ?? null,
    title: words?.children[0].title ?? null,
    button: switchButton()?.textContent ?? null,
  };
};
const useVoice = (voice) => {
  pane.voiceOptionsPaneState = stateWith(voice);
  stateWatcher?.handleChange();
};
// As Edge does: a voice picked in its list is the one in use from then on.
voices.addEventListener("change", () => useVoice(voices.value));
// The voice in use before a box is looked at.
const startWith = (voice) => {
  voices.value = voice;
  useVoice(voice);
};

const { script, showAccountsFunction, showEdgeVoiceDetailsFunction, showOutputsFunction } = JSON.parse(
  readFileSync(process.stdin.fd, "utf8"),
);
let hasEdgesLanguages = false;
let edgeVoiceDetails = {};
let outputs = null;
let accounts = { signedOut: [], signedIn: {}, canConnect: true };
const offer = (...services) => {
  const contents = { offered: services, hasEdgesLanguages, edgeVoiceDetails, outputs };
  const given = [contents, accounts, notes].map((value) => JSON.stringify(value));
  runInContext(`(${script})(${given.join(", ")})`, world);
};
const showAccounts = (known) => {
  accounts = { ...accounts, ...known };
  runInContext(`${showAccountsFunction}(${JSON.stringify(accounts)})`, world);
};
const showSignedOut = (...signedOut) => showAccounts({ signedOut });
const showSignedIn = (signedIn) => showAccounts({ signedIn });
const showEdgeVoiceDetails = (details) => {
  edgeVoiceDetails = details;
  runInContext(`${showEdgeVoiceDetailsFunction}(${JSON.stringify(details)})`, world);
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

const addEdgesVoices = () => {
  addVoices(hebrewWindowsVoice, ariaVoice, guyVoice, hebrewVoice, catalanVoice);
  // Edge tells of them all.
  useVoice(pane.voiceOptionsPaneState.currentVoiceURI);
};
const typeLanguage = (text) => {
  const { input } = languageField();
  input.write(text);
  input.press("Enter");
  input.blur();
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
  // Google has voices for a visitor, and more for an account.
  isVisitor: [
    () => {
      addVoices(otherGoogleVoice);
      accounts = { ...accounts, signedOut: ["Google"] };
      offer("Google");
    },
    () => picker().pick("Google"),
    () => connect(),
    () => showAccounts({ signedOut: [], signedIn: { Google: { name: "Ada", initials: "A", picture: null } } }),
    () => voices.pick(otherGoogleVoice),
    // The sign-in ends, and the voice with it: Edge reads on with another.
    () => {
      removeVoices(otherGoogleVoice);
      showAccounts({ signedOut: ["Google"], signedIn: {} });
      useVoice(microsoftVoice);
    },
    () => voices.pick(googleVoice),
    () => useVoice(microsoftVoice),
  ],
  showsAccount: [
    () => {
      accounts = { ...accounts, signedIn: { OpenAI: null } };
      offer("OpenAI");
    },
    () => picker().pick("OpenAI"),
    () => showSignedIn({ OpenAI: { name: "Ada Lovelace", initials: "AL", picture: null } }),
    () => showSignedIn({ OpenAI: { name: "Ada Lovelace", initials: "AL", picture: "data:picture" } }),
    () => switchButton().dispatchEvent(new Event("click")),
    () => showSignedOut("OpenAI"),
    () => showAccounts({ signedOut: [], signedIn: { OpenAI: { name: "Ada Lovelace", initials: "AL", picture: null } } }),
    () => showSignedIn({ OpenAI: { name: null, initials: "", picture: null } }),
    () => showSignedIn({}),
  ],
  isPrivate: [
    () => {
      const signedIn = { Anthropic: { name: "Ada", initials: "A", picture: null } };
      accounts = { signedOut: ["OpenAI"], signedIn, canConnect: false };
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
  outputsAlone: [
    () => {
      addEdgesVoices();
      outputs = { inUse: "default", outputs: [windowsDefault, headset] };
      offer();
    },
    () => outputList().pick(headset.id),
    () => voices.pick(ariaVoice),
    () => tellOfNewVoices(),
    () => showOutputs("default", windowsDefault),
    // A service is switched on for a while.
    () => offer("Google"),
    () => offer(),
    () => {
      outputs = null;
      offer();
    },
  ],
  edgesLanguages: [
    () => {
      addEdgesVoices();
      hasEdgesLanguages = true;
      edgeVoiceDetails = { [ariaVoice]: "Female \u00B7 Positive" };
      offer();
    },
    () => languageField().arrow.dispatchEvent(new Event("click")),
    () => typeLanguage("Hebrew"),
    () => voices.pick(hebrewWindowsVoice),
    () => typeLanguage("Hebrew"),
    () => typeLanguage("Catalan"),
    () => {
      useVoice(catalanVoice);
      tellOfNewVoices();
    },
    () => voices.type("A"),
    () => {
      hasEdgesLanguages = false;
      offer();
    },
  ],
  edgesLanguagesOfHebrewPage: [
    () => {
      addVoices(australianVoice);
      addEdgesVoices();
      startWith(hebrewWindowsVoice);
      hasEdgesLanguages = true;
      offer();
    },
    () => typeLanguage("English"),
    () => typeLanguage("Hebrew"),
    () => voices.pick(hebrewVoice),
    () => typeLanguage("English"),
    () => typeLanguage("Hebrew"),
  ],
  edgesLanguagesBesideService: [
    () => {
      addEdgesVoices();
      pageLanguage = "he-IL";
      startWith(googleVoice);
      hasEdgesLanguages = true;
      offer("Google");
    },
    () => picker().pick("Microsoft"),
    () => typeLanguage("English"),
    () => picker().pick("Google"),
    () => picker().pick("Microsoft"),
    // The service is switched off while a voice of it reads, until Edge takes another.
    () => {
      useVoice(googleVoice);
      offer();
    },
    () => offer("Google"),
    () => offer(),
    () => useVoice(hebrewVoice),
  ],
  edgesLanguagesWhileTyping: [
    () => {
      addVoices(...oddVoices);
      addEdgesVoices();
      hasEdgesLanguages = true;
      offer();
      languageField().input.write("Heb");
    },
    () => showEdgeVoiceDetails({ [hebrewVoice]: "Female \u00B7 Friendly" }),
    () => typeLanguage("Other"),
  ],
  edgesHaveNoVoiceForPage: [
    () => {
      addEdgesVoices();
      pageLanguage = "eo";
      startWith(googleVoice);
      hasEdgesLanguages = true;
      offer("Google");
    },
    () => picker().pick("Microsoft"),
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
    isKeyTaken: seen.isKeyTaken,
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
  connectLabel: connectButton()?.children.at(-1).textContent ?? null,
  toldToConnect,
  account: shownAccount(),
  toldToSwitch,
  outputs: outputList()?.options.map(({ value, children: [{ textContent }] }) => `${value} ${textContent}`) ?? [],
  output: outputList()?.value ?? null,
  toldOfOutput,
  rows: voiceOptions().map((option) => ({ value: option.value, text: option.textContent, label: option.getAttribute("label") })),
  listWrites: seen.listWrites,
  isListEdgesOwn: voices.options.every((option) => option.value && !option.disabled && option.getAttribute("label") === null),
  isBoxEdgesOwn: container.children.length === 1 && pane.shadowRoot.adoptedStyleSheets.length === 0,
});
const steps = scenarios[process.argv[2]].map((step) => {
  toldLayouts = [];
  toldToConnect = [];
  toldToSwitch = [];
  toldOfOutput = [];
  seen.listWrites = 0;
  seen.isKeyTaken = false;
  step();
  runWaiting();
  return shown();
});
console.log(JSON.stringify(steps));
