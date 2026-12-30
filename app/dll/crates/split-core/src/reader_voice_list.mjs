// Runs the reader's list of our voices (reader_prelude.h) against a fake voice list of Edge's, for a
// page language and saved picks read from its input, and prints what Edge's script would be given, as JSON.
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const { source, pageLanguage, languages, saved } = JSON.parse(readFileSync(process.stdin.fd, "utf8"));
// Of an Edge in English, whatever the computer that tests is in.
const EdgesIntl = Object.create(Intl, {
  DisplayNames: {
    value: class extends Intl.DisplayNames {
      constructor(locales = "en", options) {
        super(locales, options);
      }
    },
  },
});
const world = createContext({ Intl: EdgesIntl, Object, JSON, Map, WeakMap, navigator: { languages } });
const list = runInContext(
  `(() => {
    const attempt = (action) => { try { return action(); } catch { return undefined; } };
    const accountServices = ["Anthropic", "OpenAI"];
    const accountVoiceOwner = "chatgpt-";
    const privateAccountNote = "private";
    const languageOf = (tag) => attempt(() => new Intl.Locale(tag).language);
    ${source}
    return listOurVoices(() => ${JSON.stringify(pageLanguage)});
  })()`,
  world,
);
const native = (lang, name, localService) => ({ lang, name, voiceURI: name, localService });
const online = (lang, name) => native(lang, `Microsoft ${name} - ${lang}`, false);
const edgeVoices = [
  online("en-GB", "Sonia"),
  online("en-US", "Ava"),
  online("he-IL", "Hila"),
  online("fr-FR", "Denise"),
  online("es-ES", "Elvira"),
  online("nb-NO", "Pernille"),
  native("en-US", "Microsoft Zira", true),
];
const entry = (name, english, readsAnyLanguage, id, description = "") =>
  ({ service: "Google", name, description, id, english, readsAnyLanguage, tag: "\u2063" });
// A service that needs an account.
const claude = (name, description) =>
  ({ ...entry(name, "en-US", true, `claude-${name}`, description), service: "Anthropic", tag: "\u2062" });
// The service that reads in the voice set in the user's account.
const chatgpt = (id, name, accountVoiceId) =>
  ({ ...entry(name, "en-US", true, `chatgpt-${id}`), service: "OpenAI", tag: "\u2060", accountVoiceId });
// A service that lists its voices by language.
const stating = (name, language, description, id, english = "en-US") =>
  ({ ...entry(name, english, true, id, description), service: "Stating", language, tag: "\u2064" });
// A service that has other voices for each language, which the user picks by it.
const speaking = (name, language, isFemale) => ({
  ...entry(name, "en", true, `speaking-${name}-${language}`),
  service: "Speaking",
  language,
  isFemale,
  hasLanguageList: true,
  tag: "\u2061",
});
const offered = [
  entry("Nova", "en-US", true, "google-nova", "Male · Calm"),
  entry("Polaris", "en-GB", false, "google-E22", "Female · British Accent"),
  claude("Airy", "Female"),
  claude("Mellow"),
  stating("Capella", "en", "Female · Serene · Higher voice · British Accent", "stating-capella", "en-GB"),
  stating("Capella", "iw", "Female · רגוע · British Accent", "stating-capella", "en-GB"),
  stating("Flare", "en", "Female · American Accent", "stating-E20"),
  stating("Glow", "en", "Male", "stating-E5", "en"),
  stating("Orbit", "en", "Male · Energetic", "stating-orbit"),
  stating("Orbit", "iw", "Male · אנרגטי", "stating-orbit"),
  stating("Pavo", "en", "", "stating-pavo", "en-GB"),
  stating("Ursa", "en", "Female · Engaged", "stating-ursa"),
  stating("Ursa Minor", "en", "Female · Bright", "stating-minor"),
  speaking("Dan", "en", false),
  speaking("Dana", "en", true),
  speaking("Gila", "he", true),
  speaking("Gil", "he", false),
  speaking("Luc", "fr", false),
  speaking("Luc", "fr-CA", false),
  speaking("Eva", "es", true),
  speaking("Elsa", "es-419", true),
  speaking("Kari", "no", true),
];
list.offer(offered);
const voices = list.addTo(edgeVoices);
const listed = voices.map(({ name, lang }) => ({ name, lang }));
// What a pick of each voice is kept as, and which voice that gives back on a page of this language.
const picked = voices.map(({ voiceURI }) => {
  const pick = list.pickNamed(voiceURI);
  return { pick, back: list.voicePicked(pick, voices, pageLanguage)?.name ?? null };
});
// Which voice reads this page when that one is the pick, whatever the language it was picked in.
const carriedFrom = (pickedOn) => Object.fromEntries(offered.map(({ id, name }) =>
  [name, list.voicePicked({ added: id, pageLanguage: pickedOn }, voices, pageLanguage)?.name ?? null]));
const carried = carriedFrom(undefined);
const carriedFromEnglish = carriedFrom("en");
// Which voice reads this page when the pick is one that its service lists no more.
const readsForGone = (service) => list.voicePicked({ added: `${service}-gone` }, voices, pageLanguage)?.name ?? null;
// Which voice a saved pick of Edge's gives back when it may name one by other words.
const renamedIn = (among) =>
  Object.fromEntries(saved.map((name) => [name, list.voiceRenamed(name, among, pageLanguage)?.name ?? null]));
const renamed = renamedIn(voices);
const gone = Object.fromEntries(["google", "speaking", "unlisted"].map((service) => [service, readsForGone(service)]));
// Which voice reads, and what its text is marked with, when the pick is one of ChatGPT's: two that are
// listed, and one that is gone.
const chatgptPicksWith = (accountVoice, isPrivate) => {
  const listedAs = (id, name) => chatgpt(id, name, id === accountVoice ? "chatgpt-*" : undefined);
  list.offer([...offered, listedAs("cove", "Cove"), listedAs("juniper", "Juniper")], isPrivate);
  const chatgptVoices = list.addTo(edgeVoices);
  return Object.fromEntries(["cove", "juniper", "gone"].map((id) => {
    const pick = { added: `chatgpt-${id}` };
    const voice = list.voicePicked(pick, chatgptVoices, pageLanguage);
    return [id, voice ? { name: voice.name, id: list.idInMark(list.entryOf(voice), pick) } : null];
  }));
};
const chatgptPicks = {
  juniperInAccount: chatgptPicksWith("juniper"),
  unknownAccount: chatgptPicksWith(undefined),
  privateWindow: chatgptPicksWith("juniper", true),
};
list.offer(offered, true);
const privateVoices = list.addTo(edgeVoices);
const listedInPrivate = privateVoices.map(({ name }) => name);
const renamedInPrivate = renamedIn(privateVoices);
// The English each voice is taken for where its text is read by another one.
const english = Object.fromEntries(voices.map((voice) => list.entryOf(voice)).filter(Boolean).map((ours) => [ours.id, ours.english]));
// Which of Edge's own voices reads this page when Edge has each of its voices, or none, saved for it.
const savedOfEdges = Object.fromEntries([...edgeVoices.map(({ name }) => name), "none"].map((name) =>
  [name, pageLanguage ? list.edgesVoiceFor(name, voices, pageLanguage)?.name ?? null : null]));
const textLocale = list.textLocale(edgeVoices);
const unlistedLanguage = list.unlistedLanguage() ?? null;
console.log(JSON.stringify({ listed, listedInPrivate, picked, carried, carriedFromEnglish, gone, chatgptPicks, renamed, renamedInPrivate, savedOfEdges, english, textLocale, unlistedLanguage }));
