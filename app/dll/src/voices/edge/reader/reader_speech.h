// reader_speech.h — the part of the prelude (reader_prelude.h) that speaks:
// Google's and Claude's voices, and the Microsoft one that reads on when they
// can't. Pure: text only.
//
// The browser never gets the utterance of Edge's script. It gets a copy, whose
// events are told on, so a second voice can read the rest of the text and the
// script notices nothing: one `start`, words that move forward, one `end`. What
// that rests on in Edge's script (159.0.4402.78):
// - It speaks a block over 1000 characters as several utterances at once, so
//   ours stand in a line of their own. In the browser's, the next one would
//   start before a second voice could take over the first.
// - Whenever it starts anew in a block (a voice, a speed, Play), it cuts what
//   was read off its own copy of the text, and takes a whole one only at a word
//   it is told after a `start`. Two starts with no word between them cut twice,
//   and once nothing is left the script runs for ever. So a turn begins with
//   both events at once, however long its sound takes to come.
// - It answers `synthesis-failed` by going on with the next block, and any other
//   error by pausing at the top of the page. So neither is told: the reader is
//   paused as its own button does it, which keeps the place.
// - It stops with `pause` and `cancel`, and stops listening to its utterances
//   right after.
#pragma once
#include <string_view>

namespace edgeplus::voices::reader_prelude {

// The voice of Microsoft's nearest to one of ours, out of those in `voices`; or
// undefined. Same `lang` and gender, else the same in another region, else the
// same `lang`; an online voice before one of Windows'. The API doesn't tell a
// voice's gender, so it is known by the first name (voice_names.g.h), and a
// name that isn't there matches none. Where the gender of ours isn't known, any
// grown-up's will do.
inline constexpr std::string_view kSimilarVoice = R"js(
const similarVoice = ({ lang }, { isFemale }, voices) => {
  const favorites = ["Sonia", "Ryan", "Ava", "Andrew"].map((name) => `Microsoft ${name} Online`);
  const isAlike = ({ name }) => {
    const firstName = name.split(/\s+/)[1];
    const isWoman = women.has(firstName);
    const isMan = men.has(firstName);
    return isFemale === undefined ? isWoman || isMan : isFemale ? isWoman : isMan;
  };
  const isInLang = (voice) => voice.lang === lang;
  const microsoft = voices.filter((voice) =>
      voice.name.startsWith("Microsoft ") && languageOf(voice.lang) === languageOf(lang));
  const nearest = [(voice) => isInLang(voice) && isAlike(voice), isAlike, isInLang]
      .map((isNear) => microsoft.filter(isNear))
      .find((found) => found.length > 0) ?? [];
  const online = nearest.filter((voice) => !voice.localService);
  const favorite = online.find(({ name }) => favorites.some((start) => name.startsWith(start)));
  return favorite ?? online[0] ?? nearest[0];
};
)js";

// The line of the reader's utterances that one of our voices is to say. Who
// failed rests for a while, so that the next blocks don't wait for it: Google's
// or Claude's voice, then all of Microsoft's online ones, then Windows'. When nobody is
// left the reader pauses, and the next Play tries them all again. A text without
// a word may be turned down for that alone, so it sends nobody to rest. Asleep
// there is no mark and nothing is read.
//
// A `cancel` empties the line first, so what the browser reports afterwards is
// about a copy nobody waits for, and never taken for a failure.
inline constexpr std::string_view kReading = R"js(
const makeReading = ({ entryOf, idInMark, isOffered, textLocale, nativeVoices, nativeSpeak, nativePreload }) => {
  const restMilliseconds = 5 * 60 * 1000;
  const segmenter = new Intl.Segmenter(undefined, { granularity: "word" });
  const picks = new WeakMap();
  const restsUntil = new Map();
  let currentMark = "";
  let line = [];
  let copyBeingRead;
  let pickInUse;
  const hasWords = (text) => /[\p{L}\p{N}]/u.test(text);
  const serviceOf = (voice) => entryOf(voice) ? voice : voice.localService;
  const canRead = (voice) => {
    const ours = entryOf(voice);
    const isResting = restsUntil.get(serviceOf(voice)) > Date.now();
    const isGone = ours && !isOffered(ours);
    return !isResting && !isGone && (voice.localService || navigator.onLine);
  };
  // Our voices have one entry for every language, so the text's language says who reads on, in the
  // voice's own English when that is what the text is in.
  const readerFor = (picked) => {
    if (canRead(picked)) {
      return picked;
    }
    const voices = nativeVoices();
    const ours = entryOf(picked);
    const read = ours ? textLocale(voices) ?? picked.lang : picked.lang;
    const isInItsEnglish = ours && languageOf(read) === languageOf(ours.english);
    const lang = isInItsEnglish ? ours.english : read;
    return similarVoice({ lang }, ours, voices.filter(canRead));
  };
  const copyOf = (spoken, start = 0) => {
    const voice = currentMark ? readerFor(picks.get(spoken)) : undefined;
    if (!voice) {
      return undefined;
    }
    const copy = new SpeechSynthesisUtterance(spoken.text.slice(start).toWellFormed());
    const { rate, pitch, volume } = spoken;
    Object.assign(copy, { rate, pitch, volume });
    const ours = entryOf(voice);
    if (ours) {
      copy.lang = currentMark + (ours.isPrivatePick ? privatePickTag : "") + idInMark(ours);
    } else {
      copy.voice = voice;
      copy.lang = voice.lang;
    }
    return { copy, voice };
  };
  const tell = (spoken, type, details) =>
      spoken.dispatchEvent(new SpeechSynthesisEvent(type, { utterance: spoken, ...details }));
  const takeLine = () => {
    const waiting = line;
    line = [];
    copyBeingRead = undefined;
    pickInUse = undefined;
    return waiting;
  };
  const interrupt = (waiting) => waiting.forEach(({ spoken }) => spoken.dispatchEvent(
      new SpeechSynthesisErrorEvent("error", { utterance: spoken, error: "interrupted" })));
  const stop = () => {
    const waiting = takeLine();
    setTimeout(() => interrupt(waiting));
  };
  const pauseReader = () => {
    attempt(() => learningToolsRuntime.raiseMessageFromHost(["ReadOutLoud_Pause"]));
    interrupt(takeLine());
  };
  const begin = (turn) => {
    if (turn.isBegun) {
      return;
    }
    turn.isBegun = true;
    const { spoken } = turn;
    tell(spoken, "start");
    const words = segmenter.segment(spoken.text)[Symbol.iterator]();
    const first = words.find(({ isWordLike }) => isWordLike);
    if (first) {
      tell(spoken, "boundary", { name: "word", charIndex: first.index, charLength: first.segment.length });
    }
  };
  const listenersFor = (turn, { copy, voice }) => {
    const { spoken, heard } = turn;
    const pass = ({ type, charIndex, charLength, elapsedTime, name }) =>
        tell(spoken, type, { charIndex: heard + charIndex, charLength, elapsedTime, name });
    const finish = (tellEnd) => {
      copyBeingRead = undefined;
      line.shift();
      tellEnd();
      readNext();
    };
    return {
      boundary(event) {
        if (event.name === "word") {
          const end = heard + event.charIndex + event.charLength;
          turn.heard = Math.min(end, spoken.text.length);
        }
        pass(event);
      },
      pause: pass,
      resume: pass,
      end: (event) => finish(() => pass(event)),
      error(event) {
        if (event.error !== "synthesis-failed") {
          pauseReader();
          return;
        }
        if (hasWords(spoken.text)) {
          restsUntil.set(serviceOf(voice), Date.now() + restMilliseconds);
        }
        if (!hasWords(spoken.text.slice(turn.heard))) {
          finish(() => tell(spoken, "end", { charIndex: heard + copy.text.length }));
          return;
        }
        copyBeingRead = undefined;
        readNext();
      },
    };
  };
  const speakCopy = (turn, reader) => {
    const { copy } = reader;
    for (const [type, listener] of Object.entries(listenersFor(turn, reader))) {
      copy.addEventListener(type, (event) => {
        if (copy === copyBeingRead) {
          listener(event);
        }
      });
    }
    copyBeingRead = copy;
    nativeSpeak(copy);
  };
  // Edge preloads the next block at a `start`, but not the rest of this one.
  const preloadNextInLine = () => {
    const next = line[1] && copyOf(line[1].spoken);
    if (next && entryOf(next.voice)) {
      nativePreload(next.copy);
    }
  };
  const readNext = () => {
    const [turn] = line;
    const canBegin = turn && !copyBeingRead;
    if (!canBegin) {
      return;
    }
    const reader = copyOf(turn.spoken, turn.heard);
    if (reader) {
      speakCopy(turn, reader);
      preloadNextInLine();
    }
    begin(turn);
    if (!reader) {
      restsUntil.clear();
      pauseReader();
    }
  };
  return {
    picks,
    copyOf,
    stop,
    // Read once Edge's script has spoken all of a block and is done with it.
    read(spoken) {
      pickInUse = picks.get(spoken);
      line.push({ spoken, heard: 0, isBegun: false });
      queueMicrotask(readNext);
    },
    // When the voice that was picked for what is read is one `isLeaving` names.
    pauseIfReading(isLeaving) {
      if (pickInUse && isLeaving(entryOf(pickInUse))) {
        pauseReader();
      }
    },
    setMark(newMark) {
      currentMark = newMark;
    },
    forgetRests() {
      restsUntil.clear();
    },
  };
};
)js";

}  // namespace edgeplus::voices::reader_prelude
