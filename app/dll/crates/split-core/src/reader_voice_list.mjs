// Runs the reader's list of our voices (reader_prelude.h) against a fake voice list of Edge's, for a
// page language read from the command line, and prints what Edge's script would be given, as JSON.
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const { source, pageLanguage, languages } = JSON.parse(readFileSync(process.stdin.fd, "utf8"));
const world = createContext({ Intl, Object, JSON, Map, WeakMap, navigator: { languages } });
const list = runInContext(
  `(() => {
    const attempt = (action) => { try { return action(); } catch { return undefined; } };
    const accountServices = ["Claude", "ChatGPT"];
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
  native("en-US", "Microsoft Zira", true),
];
const entry = (name, english, readsAnyLanguage, id) => ({ service: "Google", name, description: "", id, english, readsAnyLanguage, tag: "\u2063" });
// A service whose voices are all of one English.
const claude = (name) => ({ ...entry(name, "en-US", true, `claude-${name}`), service: "Claude", tag: "\u2062" });
// A service that lists its voices by language.
const stating = (name, language, description, id, english = "en-US") =>
  ({ ...entry(name, english, true, id), service: "Stating", language, description, tag: "\u2064" });
// A service that has other voices for each language.
const speaking = (name, language, isFemale) =>
  ({ ...entry(name, "en", true, `speaking-${name}`), service: "Speaking", language, isFemale, tag: "\u2061" });
const offered = [
  { ...entry("Nova", "en-US", true, "google-nova"), description: "Calm" },
  entry("Polaris", "en-GB", false, "google-E22"),
  claude("Airy"),
  claude("Mellow"),
  stating("Capella", "en", "British Accent", "stating-capella", "en-GB"),
  stating("Flare", "en", "Female", "stating-E20"),
  stating("Glow", "en", "Male", "stating-E5", "en"),
  stating("Lyra", "iw", "ברור", "stating-lyra"),
  stating("Orbit", "en", "Energetic", "stating-orbit"),
  stating("Orbit", "iw", "אנרגטי", "stating-orbit"),
  stating("Pavo", "en", "Female", "stating-pavo", "en-GB"),
  stating("Ursa", "en", "Engaged", "stating-ursa"),
  speaking("Dan", "en", false),
  speaking("Dana", "en", true),
  speaking("Gila", "he", true),
  speaking("Gil", "he", false),
  speaking("Luc", "fr-CA", false),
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
const carried = Object.fromEntries(offered.map(({ id, name }) =>
  [name, list.voicePicked({ added: id }, voices, pageLanguage)?.name ?? null]));
// Which voice a saved pick of Edge's gives back when it may name one by other words.
const renamedIn = (among) => [
  "Nova (Bright)\u2063",
  "Google Polaris - English (United Kingdom)",
  "Airy (Soft)\u2062",
  "Nova (Calm) - en-US\u2063",
  "Nova",
  "Nova\u2063",
].map((saved) => list.voiceRenamed(saved, among, pageLanguage)?.name ?? null);
const renamed = renamedIn(voices);
list.offer(offered, true);
const renamedInPrivate = renamedIn(list.addTo(edgeVoices));
// The English each voice is taken for where its text is read by another one.
const english = Object.fromEntries(voices.map((voice) => list.entryOf(voice)).filter(Boolean).map((ours) => [ours.id, ours.english]));
const textLocale = list.textLocale(edgeVoices);
const unlistedLanguage = list.unlistedLanguage() ?? null;
console.log(JSON.stringify({ listed, picked, carried, renamed, renamedInPrivate, english, textLocale, unlistedLanguage }));
