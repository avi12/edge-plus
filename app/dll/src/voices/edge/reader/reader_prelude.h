// reader_prelude.h — the page script that adds Google's and Claude's voices to
// Read Aloud's list, in the pieces ReaderPrelude (reader_script.h) joins. Pure: text only.
//
// It runs in front of Edge's Read Aloud script, in the reader's own world: the
// SpeechSynthesis.prototype changed here is not the page's, so a site never
// sees these voices. What it relies on in Edge's script (159.0.4402.78):
// - A voice is known by its `voiceURI`, compared with `===` or by letters, and
//   the objects of the list are kept and compared, so a voice is one object for
//   good.
// - The default is the page's language's first online voice with exactly the
//   browser's locale, else Aria or Xiaoxiao, else its first online voice, and
//   with none online the same among all voices, else the first of the list. Each
//   rule looks at `lang` and `localService` alone or at Microsoft's own names,
//   so a voice that comes after one of Microsoft's with the same `lang` can't
//   win: a text only goes to Google or Anthropic after a pick.
// - The pick is saved for the page's language, and looked up in the list once
//   that language is known. A voice missing then loses its place to
//   Microsoft's, so the list must know the language by that moment.
#pragma once
#include <string_view>

namespace edgeplus::voices::reader_prelude {

// The only name the scripts leave in the reader's world. Looked up as an own
// property: an element of the page with this id is not ours.
inline constexpr std::string_view kStateName = "edgePlusGoogleVoices";

// `reader` is kStateName and `offered` the table of the voices whose service is
// switched on (each with `service`, `name`, `description`: what follows it in the
// list, or empty, `id`, `isFemale`: undefined when nobody knows, `english`: its
// locale for English, just "en" when nobody knows which, `language`: the one its
// service lists it for, undefined when it states none, `hasLanguageList`: whether
// it is on the pages of other languages too, `readsAnyLanguage`, `accountVoiceId`: on
// the voice set in the user's account only, the id that asks for whichever is set
// there, and `tag`, which ends its name in the list).
inline constexpr std::string_view kOpening = R"js((() => {
"use strict";
const attempt = (action) => {
  try {
    return action();
  } catch {
    return undefined;
  }
};
const languageOf = (tag) => attempt(() => new Intl.Locale(tag).language);
)js";

// The language of the page as Edge's reader finds it, always before it asks for
// its voices. On a web page the browser answers with a message, in a PDF the
// viewer sends an event, and the reading view has the text looked at. A reader
// that was open before us has asked already, so for it we have the text of the
// page looked at again (an open PDF has none here: its language is known the
// next time it is read).
//
// The browser's answer is of the page as it was loaded, and by what the page
// states: a site that changes its text in place, or states another language than
// it is in, is answered wrongly. So Edge's script is told what the text itself
// is found to be in, wherever that can be told.
inline constexpr std::string_view kPageLanguage = R"js(
const watchPageLanguage = ({ onVoicePicked, onReadingStarted }) => {
  const longestText = 65535;
  const isKnown = (language) => Boolean(language) && language !== "und";
  let runtime;
  let subscription;
  let found;
  const onMessage = ([type, language]) => {
    if (type === "ReadAloud_DetectedLanguage") {
      onReadingStarted();
      found = language;
    }
  };
  const onPdfData = ({ detail }) => {
    if (detail?.eventName === "pdf-language-data") {
      const { language, documentLanguage } = detail.eventData ?? {};
      found = isKnown(language) ? language : documentLanguage;
    }
  };
  let raise;
  let detect;
  const textLanguage = () => {
    const language = detect?.call(runtime, document.body.innerText.slice(0, longestText));
    // In the code that voices have: Hebrew is found as "iw".
    return isKnown(language) ? new Intl.Locale(language).toString() : undefined;
  };
  const byText = (message) => {
    const [type, , ...rest] = message;
    const language = type === "ReadAloud_DetectedLanguage" ? attempt(textLanguage) : undefined;
    return language ? [type, language, ...rest] : message;
  };
  const leaveRuntime = () => {
    subscription?.release();
    delete runtime?.detectTextLanguage;
    if (runtime && raise) {
      runtime.raiseMessageFromHost = raise;
    }
  };
  const followRuntime = () => {
    const current = globalThis.learningToolsRuntime;
    if (current === runtime) {
      return;
    }
    leaveRuntime();
    runtime = current;
    subscription = runtime.onMessageFromHost().subscribe(onMessage);
    // Edge's reader hears a pick of the user before anything else here would: it is taken first,
    // so that the saved pick Edge's script then reads is already the new one.
    raise = runtime.raiseMessageFromHost;
    runtime.raiseMessageFromHost = function (message) {
      attempt(() => {
        const [type, voiceURI] = message;
        if (type === "ReadOutLoud_ChangeVoice") {
          onVoicePicked(voiceURI);
        }
      });
      return raise.call(this, byText(message));
    };
    detect = runtime.detectTextLanguage;
    runtime.detectTextLanguage = function (text) {
      found = detect.call(this, text);
      return found;
    };
  };
  addEventListener("pdf-read-aloud-data-event", onPdfData, true);
  if (Object.hasOwn(globalThis, "learningToolsRuntime")) {
    attempt(followRuntime);
    attempt(() => runtime.detectTextLanguage(document.body.innerText.slice(0, longestText)));
  }
  return {
    current() {
      attempt(followRuntime);
      return isKnown(found) ? found : document.documentElement.lang;
    },
    stop() {
      removeEventListener("pdf-read-aloud-data-event", onPdfData, true);
      attempt(leaveRuntime);
    },
  };
};
)js";

// Our voices in Edge's list, each once. Its `lang` is the English of a voice that
// reads English only, the page's language for one known to speak others (Edge
// restores a saved pick only for a voice of the page's language). Where Microsoft
// has no online voice of that `lang` (or none at all: offline, forbidden, turned
// off) there is none of ours. A service's voices stay together in their table's
// order, whatever their accents, behind Microsoft's last one of any `lang` they have.
inline constexpr std::string_view kVoiceList = R"js(
const listOurVoices = (pageLanguage) => {
  let current = [];
  // Whether the reader's window is an InPrivate one: the voices of an account then say so
  // in their names, which is how a pick made there differs from one carried over from the
  // regular profile (whose names lack it, and so are not found in this list).
  let isPrivate = false;
  const made = new Map();
  const entries = new WeakMap();
  const likeliest = (tag) => {
    const { language, region } = new Intl.Locale(tag).maximize();
    return `${language}-${region}`;
  };
  // Norwegian has three codes: Claude says "no" of the voices for a page that says "nb".
  const spokenLanguageOf = (tag) => {
    const language = languageOf(tag);
    return ["no", "nn"].includes(language) ? "nb" : language;
  };
  const localeFor = (tag, locales) => {
    const language = spokenLanguageOf(tag);
    const isSameLanguage = (locale) => spokenLanguageOf(locale) === language;
    const wanted = [new Intl.Locale(tag).toString(), ...navigator.languages, likeliest(tag), likeliest(language)];
    return wanted.filter(isSameLanguage).find((locale) => locales.includes(locale)) ??
        locales.find(isSameLanguage);
  };
  // The locale of the online voices that a voice known to speak other languages follows: the
  // page's language. Edge puts a saved pick back only when its `lang` is the page's, so a pick of
  // ours that kept its English `lang` would be lost on the next Hebrew or French page (run).
  const pageLocale = (locales) => {
    const tag = pageLanguage();
    return languageOf(tag) && languageOf(tag) !== "en" ? localeFor(tag, locales) : undefined;
  };
  const regionOf = (tag) => attempt(() => new Intl.Locale(tag).maximize().region);
  // The country the page is for: the one it states, else the browser's for its language, else
  // that language's likeliest.
  const pageRegion = () => {
    const isStated = (tag) => attempt(() => new Intl.Locale(tag).region) &&
      spokenLanguageOf(tag) === spokenLanguageOf(pageLanguage());
    const tags = [pageLanguage(), attempt(() => document.documentElement.lang), ...navigator.languages];
    return regionOf(tags.find(isStated) ?? pageLanguage());
  };
  // A service may have voices for several countries of one language. The page's own come first, then
  // those of a part of the world, which has a number ("es-419" is Latin America's).
  const nearestFirst = (offered) => {
    const wanted = pageRegion();
    const distanceOf = ({ language }) => {
      const region = regionOf(language);
      if (!region || region === wanted) {
        return 0;
      }
      return /^\d/.test(region) ? 1 : 2;
    };
    return offered.toSorted((first, second) => distanceOf(first) - distanceOf(second));
  };
  // What is listed on this page. A service that lists its voices by language has a list for each:
  // the page's, or else that of the first language the browser prefers which it has one for, or
  // else English. The others come behind it where the box has the languages to choose from.
  const entriesForPage = () => {
    const wanted = [pageLanguage(), ...navigator.languages, "en"].map(spokenLanguageOf);
    const ofPage = (offered) => {
      const stated = offered.map(({ language }) => spokenLanguageOf(language));
      const chosen = wanted.find((language) => stated.includes(language)) ?? stated[0];
      const ofOthers = offered.filter(({ hasLanguageList }, i) => hasLanguageList && stated[i] !== chosen);
      return [...nearestFirst(offered.filter((_, i) => stated[i] === chosen)), ...ofOthers];
    };
    return [...Map.groupBy(current, ({ service }) => service).values()].flatMap(ofPage);
  };
  // In the language of Edge itself, as the box is.
  const languageNames = new Intl.DisplayNames(undefined, { type: "language", languageDisplay: "standard" });
  const languageNameOf = (tag) => attempt(() => languageNames.of(tag)) ?? tag;
  // One entry for each voice, under its own English on every page; what it reads is the text's
  // language (reader_speech.h). The box says whose voices it lists, so a name ends with its
  // service's invisible tag instead (picker.js), and with the language before it where the box has
  // a list of them: Edge knows a voice by its name alone, and Claude's of many languages share one.
  // Edge shows a voice by either of `name` and `voiceURI`, so they are one text, as Blink's are.
  const voiceFor = (entry, english, followed) => {
    const isPrivatePick = isPrivate && accountServices.includes(entry.service);
    const language = entry.hasLanguageList && languageNameOf(entry.language);
    const parts = [entry.name, entry.description, isPrivatePick && privateAccountNote, language];
    const name = `${parts.filter(Boolean).join(" \u00b7 ")}${entry.tag}`;
    const key = `${name}\n${followed.lang}`;
    if (!made.has(key)) {
      const voice = Object.freeze({ voiceURI: name, name, lang: followed.lang, localService: false, default: false });
      made.set(key, voice);
      entries.set(voice, { ...entry, english: english.lang, isPrivatePick });
    }
    return made.get(key);
  };
  const voiceNamed = (voiceURI) => [...made.values()].find((voice) => voice.voiceURI === voiceURI);
  // Whose a voice is stands first in its id, so that it is known of one no longer listed too.
  const ownerOf = (id) => id.slice(0, id.indexOf("-") + 1);
  return {
    voiceNamed,
    entryOf: (voice) => entries.get(voice),
    // A pick as Edge+ keeps it (voice_choice.rs): ours by the id a marked text carries, which
    // stays when its name changes, Edge's by its name. Of a voice that was chosen by its language,
    // the page's is kept as well: that is the one it was chosen to read.
    pickNamed(voiceURI) {
      const ours = voiceNamed(voiceURI);
      if (!ours) {
        return { edges: voiceURI };
      }
      const { id, hasLanguageList } = entries.get(ours);
      return { added: id, pageLanguage: hasLanguageList ? languageOf(pageLanguage()) : undefined };
    },
    // The voice of `voices` that `pick` names, when it can read a page in `language`. A service may
    // have others for each language: then the pick stands for the one most like it, but for pages in
    // the language it was made on, whatever voice was chosen for them there. For a voice that
    // its service lists no more, the service's first reads, but for ChatGPT's: to read in another
    // voice sets that in the user's account, which only a pick of the user's may do, so the one that
    // is set there reads. An InPrivate window's text goes to an account only after a pick of its own,
    // never by a kept one.
    voicePicked(pick, voices, language) {
      const readers = voices.filter(({ lang }) => spokenLanguageOf(lang) === spokenLanguageOf(language));
      if (pick.edges) {
        return readers.find((voice) => !entries.has(voice) && voice.voiceURI === pick.edges);
      }
      const owner = ownerOf(pick.added);
      const picked = current.find(({ id }) => id === pick.added) ??
        current.find(({ id, accountVoiceId }) => accountVoiceId && ownerOf(id) === owner);
      if (!picked && owner === accountVoiceOwner) {
        return undefined;
      }
      const ofService = readers.filter((voice) => {
        const entry = entries.get(voice);
        return entry && ownerOf(entry.id) === owner && !entry.isPrivatePick;
      });
      const isPicked = (voice) => entries.get(voice).id === picked?.id;
      const isAlike = (voice) => picked && entries.get(voice).isFemale === picked.isFemale;
      const isPickedForPage = pick.pageLanguage && spokenLanguageOf(pick.pageLanguage) === spokenLanguageOf(language);
      // Those for the page stand first (entriesForPage).
      const [first] = ofService;
      const isForPage = (voice) =>
        spokenLanguageOf(entries.get(voice).language) === spokenLanguageOf(entries.get(first).language);
      const eligible = isPickedForPage && ofService.some(isPicked) ? ofService : ofService.filter(isForPage);
      return eligible.find(isPicked) ?? eligible.find(isAlike) ?? first;
    },
    // Edge's own voice for a page in `language`: the one saved for that language, if it reads it,
    // else an online one of the page's country.
    edgesVoiceFor(savedURI, voices, language) {
      const readers = voices.filter((voice) =>
        !entries.has(voice) && spokenLanguageOf(voice.lang) === spokenLanguageOf(language));
      const online = readers.filter(({ localService }) => !localService);
      const locale = localeFor(pageLanguage(), online.map(({ lang }) => lang));
      return readers.find(({ voiceURI }) => voiceURI === savedURI) ??
        online.find(({ lang }) => lang === locale) ?? readers[0];
    },
    // The id a text for the voice of an entry carries. Where the voice reads in the place of `pick`,
    // which is gone, that asks for whichever is set in the account, so that nothing is set there.
    idInMark({ id, accountVoiceId }, pick) {
      const isPickGone = pick?.added && ownerOf(pick.added) === ownerOf(id) &&
        !current.some((entry) => entry.id === pick.added);
      return isPickGone && accountVoiceId ? accountVoiceId : id;
    },
    // The added voice that a saved pick of Edge's named before its words changed: Edge keeps a
    // pick by the whole name, which starts with the voice's own, and in earlier builds with the
    // service's before it. What follows stood in brackets or behind a dash once. An InPrivate window
    // gets no account voice this way either.
    voiceRenamed(voiceURI, voices, language) {
      if (!voiceURI || voices.some((voice) => voice.voiceURI === voiceURI)) {
        return undefined;
      }
      return voices.find((voice) => {
        const entry = entries.get(voice);
        const isReader = spokenLanguageOf(voice.lang) === spokenLanguageOf(language);
        if (!entry || entry.isPrivatePick || !isReader) {
          return false;
        }
        const [savedName] = voiceURI.replace(entry.tag, "").split(/ \u00b7 | \(| - /);
        const isOwnNameFirst = savedName === entry.name && voiceURI.endsWith(entry.tag);
        const isAfterService = savedName === `${entry.service} ${entry.name}`;
        return isOwnNameFirst || isAfterService;
      });
    },
    // The locale of the online voices that reads what the page says, English when it has none.
    textLocale(voices) {
      const locales = voices.filter((voice) => !voice.localService).map(({ lang }) => lang);
      return localeFor(pageLanguage() || "en", locales);
    },
    // The page's language, when a service that lists its voices by language has none for it.
    unlistedLanguage() {
      const language = languageOf(pageLanguage());
      const stating = Map.groupBy(current.filter((entry) => entry.language), ({ service }) => service);
      const isUnlisted = (listed) =>
        !listed.some((entry) => spokenLanguageOf(entry.language) === spokenLanguageOf(language));
      return [...stating.values()].some(isUnlisted) ? language : undefined;
    },
    isOffered: ({ id }) => current.some((entry) => entry.id === id),
    // Whether the list is another one now.
    offer(newVoices, isPrivateNow) {
      const isChanged = JSON.stringify(newVoices) !== JSON.stringify(current) || isPrivateNow !== isPrivate;
      current = newVoices;
      isPrivate = isPrivateNow;
      return isChanged;
    },
    addTo(voices) {
      const onlineVoices = voices.filter((voice) => !voice.localService);
      const lastOnline = new Map(onlineVoices.map((voice) => [voice.lang, voice]));
      const locales = [...lastOnline.keys()];
      const followed = pageLocale(locales);
      // Of unknown English, a voice is listed with those of the browser's.
      const englishOf = ({ english }) => (new Intl.Locale(english).region ? english : localeFor(english, locales));
      const ofServices = new Map();
      for (const entry of entriesForPage()) {
        const english = lastOnline.get(englishOf(entry));
        const online = (entry.readsAnyLanguage && lastOnline.get(followed)) || english;
        if (english && online) {
          const { behind, listed } = ofServices.get(entry.service) ?? { behind: 0, listed: [] };
          ofServices.set(entry.service, {
            behind: Math.max(behind, voices.indexOf(online)),
            listed: [...listed, voiceFor(entry, english, online)],
          });
        }
      }
      const listedBehind = (i) =>
        [...ofServices.values()].filter(({ behind }) => behind === i).flatMap(({ listed }) => listed);
      return voices.flatMap((voice, i) => [voice, ...listedBehind(i)]);
    },
  };
};
)js";

// The reader's speech with our voices in it. Blink takes only its own voices, so
// an utterance remembers which of ours it was given. What is spoken for it is a
// copy (reader_speech.h), whose `lang` tells the DLL the voice.
//
// The reader is paused before our voices leave its list: Edge's script would
// go on with one of Microsoft's, starting the block twice (reader_speech.h).
// Nothing of ours stays in a page that goes to the back/forward cache, where
// the DLL can't reach it. Edge's script is run again, ours in front of it, when
// such a page is read once more.
inline constexpr std::string_view kInstall = R"js(
const install = () => {
  let currentMark = mark;
  // The voice the user last picked, in this reader or, as Edge+ keeps it, anywhere before.
  let pick = null;
  let isPickedPrivately = false;
  let isPrivate = false;
  // Whether Edge's own voices are chosen by the language of the page.
  let isFollowingPage = false;
  // Whether the user picked the voice since this page began to be read. One of another language than
  // the page's was meant for this reading alone.
  let isPickedHere = false;
  let toldLanguage;
  const page = watchPageLanguage({
    onVoicePicked(voiceURI) {
      pick = pickNamed(voiceURI);
      isPickedHere = true;
      isPickedPrivately = isPrivate;
      tellPick();
    },
    onReadingStarted() {
      isPickedHere = false;
    },
  });
  const {
    addTo, edgesVoiceFor, entryOf, idInMark, isOffered, offer, pickNamed, textLocale, unlistedLanguage, voiceNamed, voicePicked, voiceRenamed,
  } = listOurVoices(page.current);
  const synthesis = SpeechSynthesis.prototype;
  const { getVoices, speak, preload } = synthesis;
  const reading = makeReading({
    entryOf,
    idInMark: (entry) => idInMark(entry, pick),
    isOffered,
    textLocale,
    nativeVoices: () => getVoices.call(speechSynthesis),
    nativeSpeak: (utterance) => speak.call(speechSynthesis, utterance),
    nativePreload: (utterance) => preload?.call(speechSynthesis, 0, [utterance]),
  });
  const { picks } = reading;
  const undo = [];
  const replace = (owner, name, replacementOf) => {
    const native = Object.getOwnPropertyDescriptor(owner, name);
    if (native) {
      Object.defineProperty(owner, name, { ...native, ...replacementOf(native) });
      undo.push(() => Object.defineProperty(owner, name, native));
    }
  };
  const refresh = () => attempt(() => speechSynthesis.onvoiceschanged?.(new Event("voiceschanged")));
  // Tells the DLL something: a preload of a text marked for that, which is never fetched or spoken.
  const tell = (text, tag) => attempt(() => {
    if (currentMark) {
      const note = new SpeechSynthesisUtterance(text);
      note.lang = `${currentMark}${tag}`;
      preload?.call(speechSynthesis, 0, [note]);
    }
  });
  const tellPick = () => tell(JSON.stringify(pick), pickTag);
  // The voices for the page's language come when the DLL has asked for them, once.
  const tellLanguage = () => {
    const language = unlistedLanguage();
    const isNew = currentMark && language && language !== toldLanguage;
    if (isNew) {
      toldLanguage = language;
      tell(language, pageLanguageTag);
    }
  };
  // The voice of Edge's own that reads this page while they follow its language. None when the user
  // picked one here, or when the voice to read it is one of ours.
  const edgesVoiceForPage = (saved, voices, language) => {
    const isOursSaved = voices.some((voice) => voice.voiceURI === saved?.voiceURI && entryOf(voice));
    const isEdges = Boolean(pick?.edges) || !isOursSaved;
    const isWanted = isFollowingPage && isEdges && !isPickedHere;
    return isWanted ? edgesVoiceFor(saved?.voiceURI, voices, language) : undefined;
  };
  // Puts the pick where Edge's script looks up the voice it saved for the page's language, so
  // that it selects it itself, on every page whose language the voice can read. Without such a
  // pick, a saved voice of ours that is named otherwise by now is found again, or else there is
  // one of Edge's own for the language.
  const putPick = (settings) => {
    const language = languageOf(page.current());
    if (!language) {
      return;
    }
    const voices = addTo(getVoices.call(speechSynthesis));
    const saved = settings.find((setting) => languageOf(setting.language) === language);
    const voice = (pick && voicePicked(pick, voices, language)) ||
      voiceRenamed(saved?.voiceURI, voices, language) || edgesVoiceForPage(saved, voices, language);
    if (!voice) {
      return;
    }
    if (saved) {
      saved.voiceURI = voice.voiceURI;
    } else {
      settings.push({ language, voiceURI: voice.voiceURI, rate: 1, version: 1 });
    }
  };
  // Edge's saved picks, as its script parses them: looked at, they have the kept pick in them.
  const keepPickIn = (preferences) => {
    let settings = preferences?.languageSettings;
    if (!Array.isArray(settings)) {
      return;
    }
    Object.defineProperty(preferences, "languageSettings", {
      configurable: true,
      enumerable: true,
      get() {
        attempt(() => putPick(settings));
        return settings;
      },
      set(next) {
        settings = next;
      },
    });
  };
  const sleep = () => {
    currentMark = "";
    reading.setMark("");
  };
  const uninstall = () => {
    sleep();
    pick = null;
    page.stop();
    removeEventListener("pagehide", onPageHide);
    undo.forEach((restore) => restore());
    delete globalThis[reader];
  };
  const onPageHide = ({ persisted }) => {
    if (persisted) {
      uninstall();
    }
  };
  const remove = () => {
    reading.pauseIfReading(() => true);
    uninstall();
    refresh();
  };
  // The list is only sent again when it is new: an open reader then shows our
  // voices at once.
  const update = ({ newMark, newVoices, isPrivateNow, isFollowingPageNow, newKeptPick }) => {
    // Another copy of the DLL has been told nothing.
    if (newMark !== currentMark) {
      toldLanguage = undefined;
    }
    currentMark = newMark;
    reading.setMark(newMark);
    isPrivate = isPrivateNow;
    isFollowingPage = isFollowingPageNow;
    // An InPrivate window's own pick is kept nowhere else, so it stays.
    if (!isPickedPrivately) {
      pick = newKeptPick;
    }
    const isStaying = (entry) => newVoices.some(({ id }) => id === entry.id);
    reading.pauseIfReading((entry) => !isStaying(entry));
    if (offer(newVoices, isPrivateNow)) {
      // A service that refused a text of a window not yet known to be InPrivate may be asked again.
      reading.forgetRests();
      refresh();
    }
  };
  const patch = () => {
    replace(JSON, "parse", (native) => ({
      value(...parsed) {
        const value = native.value.apply(this, parsed);
        attempt(() => keepPickIn(value));
        return value;
      },
    }));
    replace(synthesis, "getVoices", (native) => ({
      value() {
        const voices = native.value.call(this);
        attempt(tellLanguage);
        return attempt(() => addTo(voices)) ?? voices;
      },
    }));
    replace(synthesis, "speak", (native) => ({
      value(spoken) {
        if (picks.has(spoken)) {
          reading.read(spoken);
        } else {
          native.value.call(this, spoken);
        }
      },
    }));
    replace(synthesis, "cancel", (native) => ({
      value() {
        reading.stop();
        native.value.call(this);
      },
    }));
    replace(synthesis, "preload", (native) => ({
      value(index, utterances) {
        const copies = utterances.map((each) => picks.has(each) ? reading.copyOf(each)?.copy : each);
        native.value.call(this, index, copies.filter(Boolean));
      },
    }));
    replace(SpeechSynthesisUtterance.prototype, "voice", (native) => ({
      get() {
        return picks.get(this) ?? native.get.call(this);
      },
      set(voice) {
        // Edge may still hold a voice that an earlier copy of this script made: it is the one of
        // that name now, and Blink takes only its own.
        const isEarlier = voice && !entryOf(voice) && !(voice instanceof SpeechSynthesisVoice);
        const wanted = isEarlier ? (voiceNamed(voice.voiceURI) ?? null) : voice;
        if (entryOf(wanted)) {
          picks.set(this, wanted);
        } else {
          native.set.call(this, wanted);
          picks.delete(this);
        }
      },
    }));
  };
  const state = { remove, sleep, update, version };
  try {
    patch();
    addEventListener("pagehide", onPageHide);
    Object.defineProperty(globalThis, reader, { value: state, configurable: true });
  } catch (error) {
    remove();
    throw error;
  }
};
)js";

// `mark` is what a marked `lang` starts with. A state here that another copy of
// this script left (`version`) runs that copy's code, so it is replaced. It goes
// without the reader hearing of it: the reader would save one of Microsoft's
// voices over the pick.
inline constexpr std::string_view kStart = R"js(
attempt(() => {
  const stateLeft = Object.hasOwn(globalThis, reader) ? globalThis[reader] : undefined;
  if (stateLeft && stateLeft.version !== version) {
    const { onvoiceschanged } = speechSynthesis;
    speechSynthesis.onvoiceschanged = null;
    attempt(stateLeft.remove);
    speechSynthesis.onvoiceschanged = onvoiceschanged;
  }
  if (!Object.hasOwn(globalThis, reader)) {
    install();
  }
  globalThis[reader].update({
    newMark: mark,
    newVoices: offered,
    isPrivateNow: isPrivateWindow,
    isFollowingPageNow: hasEdgesLanguages,
    newKeptPick: keptPick,
  });
});
})();
)js";

}  // namespace edgeplus::voices::reader_prelude
